//! MTX V0.1 Rust host runtime coordinating a long-lived Julia worker over `AF_UNIX`.

use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use mtx_protocol::{
    recv_response, send_request, validate_response_for_request, ProtocolError, Request, Response,
    MAX_PROTOCOL_INT,
};
use mtx_shm::{ShmError, ShmSession};
use mtx_tensor::{StatusCode, TensorDescriptor};
use thiserror::Error;

static SOCKET_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Default Julia binary path under `D:\Packages` on WSL2 Debian.
pub const DEFAULT_JULIA_BIN: &str = "/mnt/d/Packages/julia/julia-1.11.9/bin/julia";
/// Default Julia depot path under `D:\Packages` on WSL2 Debian.
pub const DEFAULT_JULIA_DEPOT: &str = "/mnt/d/Packages/julia-depot";

/// Configuration for launching a single long-lived Julia worker.
#[derive(Debug, Clone)]
pub struct WorkerConfig {
    pub julia_bin: PathBuf,
    pub julia_project_dir: PathBuf,
    pub julia_worker_script: PathBuf,
    pub julia_depot_path: Option<PathBuf>,
    pub connect_timeout: Duration,
    pub request_timeout: Duration,
}

impl WorkerConfig {
    /// Builds default configuration relative to the `transformer/` directory.
    #[must_use]
    pub fn for_transformer_root(root: &Path) -> Self {
        let julia_bin = std::env::var_os("MTX_JULIA_BIN")
            .or_else(|| std::env::var_os("JULIA_BIN"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(DEFAULT_JULIA_BIN));
        let julia_depot_path = std::env::var_os("JULIA_DEPOT_PATH")
            .map(PathBuf::from)
            .or_else(|| Some(PathBuf::from(DEFAULT_JULIA_DEPOT)));
        let julia_project_dir = root.join("julia");
        let julia_worker_script = julia_project_dir.join("worker").join("main.jl");
        Self {
            julia_bin,
            julia_project_dir,
            julia_worker_script,
            julia_depot_path,
            connect_timeout: Duration::from_secs(60),
            request_timeout: Duration::from_secs(30),
        }
    }
}

/// Errors produced by the host worker lifecycle and RPC execution.
#[derive(Debug, Error)]
pub enum HostError {
    #[error(transparent)]
    Protocol(#[from] ProtocolError),
    #[error(transparent)]
    Shm(#[from] ShmError),
    #[error("worker startup failed: {0}")]
    Startup(String),
    #[error("worker I/O failure: {0}")]
    Io(String),
    #[error("worker did not release shared-memory mapping for request {request_id}")]
    UnconfirmedRelease { request_id: u64 },
    #[error("worker returned error status {status}: {message}")]
    RemoteStatus { status: i32, message: String },
}

impl HostError {
    #[must_use]
    pub const fn status_code(&self) -> StatusCode {
        match self {
            Self::Protocol(e) => e.status_code(),
            Self::Shm(e) => e.status_code(),
            Self::Startup(_) | Self::Io(_) => StatusCode::ErrWorkerIo,
            Self::UnconfirmedRelease { .. } => StatusCode::ErrStateViolation,
            Self::RemoteStatus { status, .. } => match StatusCode::from_i32(*status) {
                Some(code) => code,
                None => StatusCode::ErrInternal,
            },
        }
    }
}

/// Synchronous, single-in-flight handle to a long-lived Julia worker process.
pub struct WorkerHandle {
    child: Child,
    stream: UnixStream,
    socket_dir: PathBuf,
    socket_path: PathBuf,
    next_request_id: u64,
    closed: bool,
}

impl WorkerHandle {
    /// Starts the Unix domain socket server, spawns the Julia worker, accepts the
    /// connection, and completes the versioned `handshake` referencing `shm.dir()`.
    pub fn spawn(config: &WorkerConfig, shm: &ShmSession) -> Result<Self, HostError> {
        let socket_dir = create_private_socket_dir()?;
        let socket_path = socket_dir.join("mtx.sock");
        let listener = UnixListener::bind(&socket_path).map_err(|e| {
            let _ = fs::remove_dir_all(&socket_dir);
            HostError::Startup(format!("bind({}) failed: {e}", socket_path.display()))
        })?;
        fs::set_permissions(&socket_path, fs::Permissions::from_mode(0o600)).map_err(|e| {
            let _ = fs::remove_file(&socket_path);
            let _ = fs::remove_dir_all(&socket_dir);
            HostError::Startup(format!("chmod({}) failed: {e}", socket_path.display()))
        })?;
        listener.set_nonblocking(true).map_err(|e| {
            let _ = fs::remove_file(&socket_path);
            let _ = fs::remove_dir_all(&socket_dir);
            HostError::Startup(format!("set_nonblocking failed: {e}"))
        })?;

        let mut cmd = Command::new(&config.julia_bin);
        cmd.arg("--startup-file=no")
            .arg("--history-file=no")
            .arg(format!("--project={}", config.julia_project_dir.display()))
            .arg(&config.julia_worker_script)
            .arg(&socket_path)
            .stdin(Stdio::null())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit());
        if let Some(depot) = &config.julia_depot_path {
            cmd.env("JULIA_DEPOT_PATH", depot);
        }

        let mut child = cmd.spawn().map_err(|e| {
            let _ = fs::remove_file(&socket_path);
            let _ = fs::remove_dir_all(&socket_dir);
            HostError::Startup(format!("spawn({}) failed: {e}", config.julia_bin.display()))
        })?;

        let stream = match accept_with_timeout(&listener, &mut child, config.connect_timeout) {
            Ok(s) => s,
            Err(err) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = fs::remove_file(&socket_path);
                let _ = fs::remove_dir_all(&socket_dir);
                return Err(err);
            }
        };
        drop(listener);

        stream.set_nonblocking(false).map_err(|e| {
            let _ = child.kill();
            let _ = child.wait();
            let _ = fs::remove_file(&socket_path);
            let _ = fs::remove_dir_all(&socket_dir);
            HostError::Startup(format!("stream set_nonblocking(false) failed: {e}"))
        })?;
        stream
            .set_read_timeout(Some(config.request_timeout))
            .map_err(|e| HostError::Startup(format!("set_read_timeout failed: {e}")))?;
        stream
            .set_write_timeout(Some(config.request_timeout))
            .map_err(|e| HostError::Startup(format!("set_write_timeout failed: {e}")))?;

        let mut handle = Self {
            child,
            stream,
            socket_dir,
            socket_path,
            next_request_id: 1,
            closed: false,
        };

        let shm_dir_str = shm
            .dir()
            .to_str()
            .ok_or_else(|| HostError::Startup("shm_dir is not valid UTF-8".to_owned()))?
            .to_owned();
        let req = Request::handshake(handle.alloc_request_id(), shm_dir_str);
        let resp = handle.round_trip(&req)?;
        if !resp.is_ok() {
            handle.force_terminate();
            return Err(HostError::RemoteStatus {
                status: resp.status,
                message: resp.message,
            });
        }
        Ok(handle)
    }

    /// Returns the OS process ID of the Julia worker.
    #[must_use]
    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    /// Sends a `ping` request and checks for an `OK` response.
    pub fn ping(&mut self) -> Result<Response, HostError> {
        let req = Request::ping(self.alloc_request_id());
        let resp = self.round_trip(&req)?;
        if !resp.is_ok() {
            return Err(HostError::RemoteStatus {
                status: resp.status,
                message: resp.message,
            });
        }
        Ok(resp)
    }

    /// Asks the worker to write the deterministic FP32 test pattern into `desc`.
    ///
    /// Enforces the `Allocated/Acknowledged -> Mapped -> Executing -> Released -> Acknowledged`
    /// state machine before returning control of the region to Rust.
    pub fn test_pattern_write(
        &mut self,
        shm: &mut ShmSession,
        desc: &TensorDescriptor,
        seed: u64,
    ) -> Result<Response, HostError> {
        self.execute_tensor_op(shm, desc, seed, true)
    }

    /// Asks the worker to verify the deterministic FP32 test pattern inside `desc`.
    pub fn test_pattern_verify(
        &mut self,
        shm: &mut ShmSession,
        desc: &TensorDescriptor,
        seed: u64,
    ) -> Result<Response, HostError> {
        self.execute_tensor_op(shm, desc, seed, false)
    }

    /// Sends a raw pre-built request (useful for negative protocol/descriptor tests).
    pub fn send_raw_request(&mut self, req: &Request) -> Result<Response, HostError> {
        self.round_trip(req)
    }

    /// Sends a raw frame payload directly on the control socket (for negative framing tests).
    pub fn send_raw_frame_and_recv(&mut self, payload: &[u8]) -> Result<Response, HostError> {
        mtx_protocol::write_frame(&mut self.stream, payload)?;
        let resp = recv_response(&mut self.stream)?;
        Ok(resp)
    }

    /// Sends an arbitrary frame length header (for oversized/zero-length negative tests).
    pub fn send_raw_length_header(&mut self, len: u32) -> Result<Response, HostError> {
        use std::io::Write;
        self.stream
            .write_all(&len.to_be_bytes())
            .map_err(|e| HostError::Io(e.to_string()))?;
        self.stream
            .flush()
            .map_err(|e| HostError::Io(e.to_string()))?;
        let resp = recv_response(&mut self.stream)?;
        Ok(resp)
    }

    /// Gracefully shuts down the Julia worker and removes socket artifacts.
    pub fn shutdown(mut self) -> Result<(), HostError> {
        if !self.closed {
            let req = Request::shutdown(self.alloc_request_id());
            let _ = self.round_trip(&req);
            let _ = self.child.wait();
            self.closed = true;
        }
        self.cleanup_socket();
        Ok(())
    }

    /// Forcibly terminates the worker process (e.g., after protocol failure or crash tests)
    /// and waits for OS reaping before returning.
    pub fn force_terminate(&mut self) {
        if !self.closed {
            let _ = self.child.kill();
            let _ = self.child.wait();
            self.closed = true;
        }
        self.cleanup_socket();
    }

    fn execute_tensor_op(
        &mut self,
        shm: &mut ShmSession,
        desc: &TensorDescriptor,
        seed: u64,
        is_write: bool,
    ) -> Result<Response, HostError> {
        shm.validate_descriptor(desc)?;
        if is_write {
            desc.validate_non_aliasing_for_write()
                .map_err(ShmError::from)?;
        } else if !desc.access.allows_read() {
            return Err(HostError::Shm(ShmError::Tensor(
                mtx_tensor::TensorError::AccessViolation(
                    "tensor descriptor is write-only".to_owned(),
                ),
            )));
        }

        let region_id = desc.region_id.clone();
        let generation = desc.generation;
        shm.mark_mapped(&region_id, generation)?;
        shm.mark_executing(&region_id, generation)?;

        let req_id = self.alloc_request_id();
        let req = if is_write {
            Request::test_pattern_write(req_id, desc.clone(), seed)
        } else {
            Request::test_pattern_verify(req_id, desc.clone(), seed)
        };

        let resp = match self.round_trip(&req) {
            Ok(r) => r,
            Err(err) => {
                let _ = shm.mark_failed(&region_id, generation);
                self.force_terminate();
                return Err(err);
            }
        };

        if !resp.released {
            let _ = shm.mark_failed(&region_id, generation);
            self.force_terminate();
            return Err(HostError::UnconfirmedRelease { request_id: req_id });
        }

        shm.mark_released(&region_id, generation)?;
        shm.mark_acknowledged(&region_id, generation)?;

        if !resp.is_ok() {
            return Err(HostError::RemoteStatus {
                status: resp.status,
                message: resp.message,
            });
        }
        Ok(resp)
    }

    fn alloc_request_id(&mut self) -> u64 {
        let id = self.next_request_id;
        if self.next_request_id >= MAX_PROTOCOL_INT {
            self.next_request_id = 1;
        } else {
            self.next_request_id += 1;
        }
        id
    }

    fn round_trip(&mut self, req: &Request) -> Result<Response, HostError> {
        send_request(&mut self.stream, req)?;
        let resp = recv_response(&mut self.stream)?;
        validate_response_for_request(req, &resp)?;
        Ok(resp)
    }

    fn cleanup_socket(&self) {
        let _ = fs::remove_file(&self.socket_path);
        let _ = fs::remove_dir(&self.socket_dir);
    }
}

impl Drop for WorkerHandle {
    fn drop(&mut self) {
        if !self.closed {
            let _ = self.child.kill();
            let _ = self.child.wait();
            self.closed = true;
        }
        self.cleanup_socket();
    }
}

fn accept_with_timeout(
    listener: &UnixListener,
    child: &mut Child,
    timeout: Duration,
) -> Result<UnixStream, HostError> {
    let deadline = Instant::now() + timeout;
    loop {
        match listener.accept() {
            Ok((stream, _addr)) => return Ok(stream),
            Err(err) if err.kind() == ErrorKind::WouldBlock => {
                if let Some(status) = child
                    .try_wait()
                    .map_err(|e| HostError::Startup(format!("try_wait failed: {e}")))?
                {
                    return Err(HostError::Startup(format!(
                        "Julia worker exited early with {status} before connecting"
                    )));
                }
                if Instant::now() >= deadline {
                    return Err(HostError::Startup(format!(
                        "timed out after {timeout:?} waiting for Julia worker connection"
                    )));
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(err) => {
                return Err(HostError::Startup(format!("accept failed: {err}")));
            }
        }
    }
}

fn create_private_socket_dir() -> Result<PathBuf, HostError> {
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    let pid = std::process::id();
    let seq = SOCKET_COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = base.join(format!("mtx-sock-{pid}-{seq}-{nanos:x}"));
    fs::create_dir(&dir)
        .map_err(|e| HostError::Startup(format!("create_dir({}) failed: {e}", dir.display())))?;
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).map_err(|e| {
        let _ = fs::remove_dir(&dir);
        HostError::Startup(format!("chmod({}) failed: {e}", dir.display()))
    })?;
    Ok(dir)
}
