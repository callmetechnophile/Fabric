//! MTX V0.1 Linux `/dev/shm` shared-memory lifecycle manager.
//!
//! Rust owns creation, sizing, initialization, generation tracking, and removal.
//! Process-local mapped pointers are never exposed across IPC.

use std::collections::HashMap;
use std::ffi::CString;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::ptr::{self, NonNull};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use mtx_tensor::{
    validate_region_id, StatusCode, TensorDescriptor, TensorError, F32_BYTES, MIN_ALIGNMENT,
};
use thiserror::Error;

/// Default base directory for Linux shared-memory backing files.
pub const DEFAULT_SHM_ROOT: &str = "/dev/shm";

static SESSION_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Explicit request/mapping lifecycle state for a shared-memory region.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegionState {
    Allocated,
    Mapped,
    Executing,
    Released,
    Acknowledged,
    Failed,
}

/// Portable handle identifying an allocated shared-memory region without any pointer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionHandle {
    pub region_id: String,
    pub generation: u64,
    pub capacity_bytes: u64,
}

/// Errors produced by shared-memory allocation, validation, or lifecycle transitions.
#[derive(Debug, Error)]
pub enum ShmError {
    #[error(transparent)]
    Tensor(#[from] TensorError),
    #[error("stale generation for region '{region_id}': expected {expected}, got {actual}")]
    StaleGeneration {
        region_id: String,
        expected: u64,
        actual: u64,
    },
    #[error("unknown region '{0}'")]
    UnknownRegion(String),
    #[error("invalid lifecycle transition for region '{region_id}': {from:?} -> {action}")]
    StateViolation {
        region_id: String,
        from: RegionState,
        action: &'static str,
    },
    #[error("shared-memory I/O error: {0}")]
    Io(String),
    #[error("alignment violation: {0}")]
    Alignment(String),
    #[error("bounds violation: {0}")]
    OutOfBounds(String),
}

impl ShmError {
    #[must_use]
    pub const fn status_code(&self) -> StatusCode {
        match self {
            Self::Tensor(e) => e.status_code(),
            Self::StaleGeneration { .. } => StatusCode::ErrStaleGeneration,
            Self::UnknownRegion(_) => StatusCode::ErrInvalidRegionId,
            Self::StateViolation { .. } => StatusCode::ErrStateViolation,
            Self::Io(_) => StatusCode::ErrShmIo,
            Self::Alignment(_) => StatusCode::ErrInvalidDescriptor,
            Self::OutOfBounds(_) => StatusCode::ErrOutOfBounds,
        }
    }
}

struct MappedRegion {
    ptr: NonNull<u8>,
    len: usize,
    path: PathBuf,
    generation: u64,
    capacity_bytes: u64,
    state: RegionState,
}

// SAFETY: MappedRegion owns a private process-local MAP_SHARED mapping; access is
// exclusively synchronized through `&mut ShmSession`.
unsafe impl Send for MappedRegion {}

impl MappedRegion {
    fn create(path: PathBuf, capacity_bytes: u64, generation: u64) -> Result<Self, ShmError> {
        let len = usize::try_from(capacity_bytes)
            .map_err(|_| ShmError::OutOfBounds("capacity_bytes exceeds usize".to_owned()))?;
        if len == 0 {
            return Err(ShmError::OutOfBounds(
                "region capacity_bytes must be > 0".to_owned(),
            ));
        }
        let c_path = path_to_cstring(&path)?;

        // SAFETY: `c_path` is a valid NUL-terminated string. O_CREAT | O_EXCL | O_NOFOLLOW
        // guarantees we never overwrite or follow an existing symlink, and mode 0o600
        // restricts access to the current user.
        let fd = unsafe {
            libc::open(
                c_path.as_ptr(),
                libc::O_CREAT | libc::O_EXCL | libc::O_RDWR | libc::O_CLOEXEC | libc::O_NOFOLLOW,
                0o600_u32,
            )
        };
        if fd < 0 {
            return Err(ShmError::Io(format!(
                "open({}) failed: {}",
                path.display(),
                std::io::Error::last_os_error()
            )));
        }

        let result = (|| -> Result<NonNull<u8>, ShmError> {
            let off = libc::off_t::try_from(capacity_bytes)
                .map_err(|_| ShmError::OutOfBounds("capacity_bytes exceeds off_t".to_owned()))?;
            // SAFETY: `fd` is a valid open writable file descriptor created above.
            if unsafe { libc::ftruncate(fd, off) } != 0 {
                return Err(ShmError::Io(format!(
                    "ftruncate({}) failed: {}",
                    path.display(),
                    std::io::Error::last_os_error()
                )));
            }

            // Ensure exact 0o600 permissions regardless of umask narrowing.
            // SAFETY: `fd` is valid and owned by the current process.
            if unsafe { libc::fchmod(fd, 0o600) } != 0 {
                return Err(ShmError::Io(format!(
                    "fchmod({}) failed: {}",
                    path.display(),
                    std::io::Error::last_os_error()
                )));
            }

            // Verify ownership, file type, mode, and exact size via fstat.
            verify_fd_private_regular(fd, capacity_bytes)?;

            // SAFETY: `fd` is valid and sized to `len > 0`. MAP_SHARED maps the backing
            // shm file into this process's virtual address space.
            let raw = unsafe {
                libc::mmap(
                    ptr::null_mut(),
                    len,
                    libc::PROT_READ | libc::PROT_WRITE,
                    libc::MAP_SHARED,
                    fd,
                    0,
                )
            };
            if raw == libc::MAP_FAILED {
                return Err(ShmError::Io(format!(
                    "mmap({}) failed: {}",
                    path.display(),
                    std::io::Error::last_os_error()
                )));
            }
            let ptr = NonNull::new(raw.cast::<u8>())
                .ok_or_else(|| ShmError::Io("mmap returned null pointer".to_owned()))?;
            if !(ptr.as_ptr() as usize).is_multiple_of(MIN_ALIGNMENT as usize) {
                // SAFETY: `ptr` and `len` come directly from the successful `mmap` call above.
                unsafe {
                    let _ = libc::munmap(ptr.as_ptr().cast::<libc::c_void>(), len);
                }
                return Err(ShmError::Alignment(format!(
                    "mmap base address is not {MIN_ALIGNMENT}-byte aligned"
                )));
            }
            Ok(ptr)
        })();

        // SAFETY: `fd` was opened successfully above; the mapping stays valid after closing `fd`.
        unsafe {
            let _ = libc::close(fd);
        }

        match result {
            Ok(ptr) => Ok(Self {
                ptr,
                len,
                path,
                generation,
                capacity_bytes,
                state: RegionState::Allocated,
            }),
            Err(err) => {
                let _ = fs::remove_file(&path);
                Err(err)
            }
        }
    }

    fn as_slice(&self) -> &[u8] {
        // SAFETY: `self.ptr` is a valid mmap of `self.len` bytes alive for `&self`.
        unsafe { std::slice::from_raw_parts(self.ptr.as_ptr(), self.len) }
    }

    fn as_mut_slice(&mut self) -> &mut [u8] {
        // SAFETY: `self.ptr` is a valid writable mmap of `self.len` bytes with exclusive `&mut self`.
        unsafe { std::slice::from_raw_parts_mut(self.ptr.as_ptr(), self.len) }
    }

    fn ensure_host_accessible(
        &self,
        region_id: &str,
        action: &'static str,
    ) -> Result<(), ShmError> {
        match self.state {
            RegionState::Allocated | RegionState::Acknowledged => Ok(()),
            other => Err(ShmError::StateViolation {
                region_id: region_id.to_owned(),
                from: other,
                action,
            }),
        }
    }
}

impl Drop for MappedRegion {
    fn drop(&mut self) {
        // SAFETY: `self.ptr` and `self.len` are from the matching `mmap` in `create`, and
        // `drop` runs exactly once.
        unsafe {
            let _ = libc::munmap(self.ptr.as_ptr().cast::<libc::c_void>(), self.len);
        }
        let _ = fs::remove_file(&self.path);
    }
}

/// Owner of a private `/dev/shm` session directory and all allocated tensor regions.
pub struct ShmSession {
    dir: PathBuf,
    next_generation: u64,
    regions: HashMap<String, MappedRegion>,
}

impl ShmSession {
    /// Creates a new user-private session directory (`0o700`) under `/dev/shm`.
    pub fn new() -> Result<Self, ShmError> {
        Self::new_in(Path::new(DEFAULT_SHM_ROOT))
    }

    /// Creates a new user-private session directory (`0o700`) under the specified root.
    pub fn new_in(root: &Path) -> Result<Self, ShmError> {
        let pid = std::process::id();
        let seq = SESSION_COUNTER.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = root.join(format!("mtx-{pid}-{seq}-{nanos:x}"));
        create_private_dir(&dir)?;
        Ok(Self {
            dir,
            next_generation: 1,
            regions: HashMap::new(),
        })
    }

    /// Returns the absolute path of the private session directory.
    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Allocates and maps a new `0o600` region sized to at least `MIN_ALIGNMENT` bytes.
    pub fn allocate(&mut self, region_id: &str, min_bytes: u64) -> Result<RegionHandle, ShmError> {
        validate_region_id(region_id)?;
        if let Some(existing) = self.regions.get(region_id) {
            return Err(ShmError::StateViolation {
                region_id: region_id.to_owned(),
                from: existing.state,
                action: "allocate duplicate region_id",
            });
        }
        let align = u64::from(MIN_ALIGNMENT);
        let capacity_bytes = align_up(min_bytes.max(align), align)?;
        let generation = self.next_generation;
        self.next_generation = self
            .next_generation
            .checked_add(1)
            .ok_or_else(|| ShmError::OutOfBounds("generation counter exhausted".to_owned()))?;

        let path = self.dir.join(region_id);
        let region = MappedRegion::create(path, capacity_bytes, generation)?;
        self.regions.insert(region_id.to_owned(), region);
        Ok(RegionHandle {
            region_id: region_id.to_owned(),
            generation,
            capacity_bytes,
        })
    }

    /// Returns the current lifecycle state of a region.
    pub fn state(&self, region_id: &str) -> Result<RegionState, ShmError> {
        self.regions
            .get(region_id)
            .map(|r| r.state)
            .ok_or_else(|| ShmError::UnknownRegion(region_id.to_owned()))
    }

    /// Returns the backing file path for a region.
    pub fn region_path(&self, region_id: &str) -> Result<PathBuf, ShmError> {
        self.regions
            .get(region_id)
            .map(|r| r.path.clone())
            .ok_or_else(|| ShmError::UnknownRegion(region_id.to_owned()))
    }

    /// Validates a tensor descriptor against the active host-owned region and generation.
    pub fn validate_descriptor(&self, desc: &TensorDescriptor) -> Result<(), ShmError> {
        let _ = desc.validate()?;
        let entry = self.get_checked(desc.region_id.as_str(), desc.generation)?;
        if desc.capacity_bytes > entry.capacity_bytes {
            return Err(ShmError::OutOfBounds(format!(
                "descriptor capacity_bytes {} exceeds region capacity {}",
                desc.capacity_bytes, entry.capacity_bytes
            )));
        }
        Ok(())
    }

    /// Transitions a region from `Allocated` or `Acknowledged` into `Mapped`.
    pub fn mark_mapped(&mut self, region_id: &str, generation: u64) -> Result<(), ShmError> {
        let entry = self.get_checked_mut(region_id, generation)?;
        match entry.state {
            RegionState::Allocated | RegionState::Acknowledged => {
                entry.state = RegionState::Mapped;
                Ok(())
            }
            other => Err(ShmError::StateViolation {
                region_id: region_id.to_owned(),
                from: other,
                action: "mark_mapped",
            }),
        }
    }

    /// Transitions a region from `Mapped` into `Executing`.
    pub fn mark_executing(&mut self, region_id: &str, generation: u64) -> Result<(), ShmError> {
        let entry = self.get_checked_mut(region_id, generation)?;
        if entry.state != RegionState::Mapped {
            return Err(ShmError::StateViolation {
                region_id: region_id.to_owned(),
                from: entry.state,
                action: "mark_executing",
            });
        }
        entry.state = RegionState::Executing;
        Ok(())
    }

    /// Transitions a region from `Executing` or `Mapped` into `Released`.
    pub fn mark_released(&mut self, region_id: &str, generation: u64) -> Result<(), ShmError> {
        let entry = self.get_checked_mut(region_id, generation)?;
        match entry.state {
            RegionState::Executing | RegionState::Mapped => {
                entry.state = RegionState::Released;
                Ok(())
            }
            other => Err(ShmError::StateViolation {
                region_id: region_id.to_owned(),
                from: other,
                action: "mark_released",
            }),
        }
    }

    /// Transitions a region from `Released` into `Acknowledged`.
    pub fn mark_acknowledged(&mut self, region_id: &str, generation: u64) -> Result<(), ShmError> {
        let entry = self.get_checked_mut(region_id, generation)?;
        if entry.state != RegionState::Released {
            return Err(ShmError::StateViolation {
                region_id: region_id.to_owned(),
                from: entry.state,
                action: "mark_acknowledged",
            });
        }
        entry.state = RegionState::Acknowledged;
        Ok(())
    }

    /// Marks a region as `Failed` (e.g., after worker crash or unconfirmed release).
    pub fn mark_failed(&mut self, region_id: &str, generation: u64) -> Result<(), ShmError> {
        let entry = self.get_checked_mut(region_id, generation)?;
        entry.state = RegionState::Failed;
        Ok(())
    }

    /// Fills the entire region with an FP32 value (host must have exclusive ownership).
    pub fn fill_f32(
        &mut self,
        region_id: &str,
        generation: u64,
        value: f32,
    ) -> Result<(), ShmError> {
        let entry = self.get_checked_mut(region_id, generation)?;
        entry.ensure_host_accessible(region_id, "fill_f32")?;
        let bytes = value.to_ne_bytes();
        let slice = entry.as_mut_slice();
        for chunk in slice.as_chunks_mut::<{ F32_BYTES as usize }>().0 {
            chunk.copy_from_slice(&bytes);
        }
        Ok(())
    }

    /// Writes a single FP32 value at a validated byte offset inside the region.
    pub fn write_f32(
        &mut self,
        region_id: &str,
        generation: u64,
        byte_offset: u64,
        value: f32,
    ) -> Result<(), ShmError> {
        let entry = self.get_checked_mut(region_id, generation)?;
        entry.ensure_host_accessible(region_id, "write_f32")?;
        let start = checked_f32_range(byte_offset, entry.capacity_bytes)?;
        let slice = entry.as_mut_slice();
        slice[start..start + 4].copy_from_slice(&value.to_ne_bytes());
        Ok(())
    }

    /// Reads a single FP32 value at a validated byte offset inside the region.
    pub fn read_f32(
        &self,
        region_id: &str,
        generation: u64,
        byte_offset: u64,
    ) -> Result<f32, ShmError> {
        let entry = self.get_checked(region_id, generation)?;
        entry.ensure_host_accessible(region_id, "read_f32")?;
        let start = checked_f32_range(byte_offset, entry.capacity_bytes)?;
        let slice = entry.as_slice();
        let mut buf = [0_u8; 4];
        buf.copy_from_slice(&slice[start..start + 4]);
        Ok(f32::from_ne_bytes(buf))
    }

    /// Reads a raw byte snapshot of the region (host must have exclusive ownership).
    pub fn read_bytes(&self, region_id: &str, generation: u64) -> Result<Vec<u8>, ShmError> {
        let entry = self.get_checked(region_id, generation)?;
        entry.ensure_host_accessible(region_id, "read_bytes")?;
        Ok(entry.as_slice().to_vec())
    }

    /// Unmaps and unlinks a region only if the worker does not hold a mapping.
    pub fn remove_region(&mut self, region_id: &str, generation: u64) -> Result<(), ShmError> {
        let entry = self.get_checked(region_id, generation)?;
        entry.ensure_host_accessible(region_id, "remove_region")?;
        let _ = self.regions.remove(region_id);
        Ok(())
    }

    /// Forces removal of a failed/uncertain region strictly after verified worker exit.
    pub fn force_remove_after_worker_exit(
        &mut self,
        region_id: &str,
        generation: u64,
    ) -> Result<(), ShmError> {
        let _ = self.get_checked(region_id, generation)?;
        let _ = self.regions.remove(region_id);
        Ok(())
    }

    /// Unmaps and removes all regions and removes the session directory.
    /// Returns an error if any region is still in `Mapped`, `Executing`, or `Released` state.
    pub fn cleanup(mut self) -> Result<(), ShmError> {
        for (id, entry) in &self.regions {
            if matches!(
                entry.state,
                RegionState::Mapped | RegionState::Executing | RegionState::Released
            ) {
                return Err(ShmError::StateViolation {
                    region_id: id.clone(),
                    from: entry.state,
                    action: "cleanup while worker mapping active",
                });
            }
        }
        self.regions.clear();
        let _ = fs::remove_dir(&self.dir);
        Ok(())
    }

    fn get_checked(&self, region_id: &str, generation: u64) -> Result<&MappedRegion, ShmError> {
        let entry = self
            .regions
            .get(region_id)
            .ok_or_else(|| ShmError::UnknownRegion(region_id.to_owned()))?;
        if entry.generation != generation {
            return Err(ShmError::StaleGeneration {
                region_id: region_id.to_owned(),
                expected: entry.generation,
                actual: generation,
            });
        }
        Ok(entry)
    }

    fn get_checked_mut(
        &mut self,
        region_id: &str,
        generation: u64,
    ) -> Result<&mut MappedRegion, ShmError> {
        let entry = self
            .regions
            .get_mut(region_id)
            .ok_or_else(|| ShmError::UnknownRegion(region_id.to_owned()))?;
        if entry.generation != generation {
            return Err(ShmError::StaleGeneration {
                region_id: region_id.to_owned(),
                expected: entry.generation,
                actual: generation,
            });
        }
        Ok(entry)
    }
}

impl Drop for ShmSession {
    fn drop(&mut self) {
        self.regions.clear();
        let _ = fs::remove_dir(&self.dir);
    }
}

fn align_up(value: u64, align: u64) -> Result<u64, ShmError> {
    let rem = value % align;
    if rem == 0 {
        Ok(value)
    } else {
        value
            .checked_add(align - rem)
            .ok_or_else(|| ShmError::OutOfBounds("aligned size overflow".to_owned()))
    }
}

fn checked_f32_range(byte_offset: u64, capacity_bytes: u64) -> Result<usize, ShmError> {
    if !byte_offset.is_multiple_of(F32_BYTES) {
        return Err(ShmError::Alignment(format!(
            "byte_offset {byte_offset} is not 4-byte aligned for f32"
        )));
    }
    let end = byte_offset
        .checked_add(F32_BYTES)
        .ok_or_else(|| ShmError::OutOfBounds("byte_offset + 4 overflow".to_owned()))?;
    if end > capacity_bytes {
        return Err(ShmError::OutOfBounds(format!(
            "range [{byte_offset}, {end}) exceeds capacity_bytes {capacity_bytes}"
        )));
    }
    usize::try_from(byte_offset)
        .map_err(|_| ShmError::OutOfBounds("byte_offset exceeds usize".to_owned()))
}

fn path_to_cstring(path: &Path) -> Result<CString, ShmError> {
    CString::new(path.as_os_str().as_bytes())
        .map_err(|_| ShmError::Io("path contains interior NUL byte".to_owned()))
}

fn current_euid() -> u32 {
    // SAFETY: `geteuid` has no preconditions and cannot fail.
    unsafe { libc::geteuid() }
}

fn create_private_dir(dir: &Path) -> Result<(), ShmError> {
    let c_dir = path_to_cstring(dir)?;
    // SAFETY: `c_dir` is a valid NUL-terminated path; mode 0o700 restricts access to owner.
    if unsafe { libc::mkdir(c_dir.as_ptr(), 0o700) } != 0 {
        return Err(ShmError::Io(format!(
            "mkdir({}) failed: {}",
            dir.display(),
            std::io::Error::last_os_error()
        )));
    }
    // Enforce exact 0o700 regardless of umask.
    // SAFETY: `c_dir` is a valid NUL-terminated path pointing to the directory just created.
    if unsafe { libc::chmod(c_dir.as_ptr(), 0o700) } != 0 {
        let err = std::io::Error::last_os_error();
        let _ = fs::remove_dir(dir);
        return Err(ShmError::Io(format!(
            "chmod({}) failed: {err}",
            dir.display()
        )));
    }
    let meta = fs::symlink_metadata(dir)
        .map_err(|e| ShmError::Io(format!("stat({}) failed: {e}", dir.display())))?;
    let mode = meta.mode() & 0o777;
    if !meta.file_type().is_dir() || mode != 0o700 || meta.uid() != current_euid() {
        let _ = fs::remove_dir(dir);
        return Err(ShmError::Io(format!(
            "created shm dir {} failed privacy check (mode={mode:o}, uid={})",
            dir.display(),
            meta.uid()
        )));
    }
    Ok(())
}

fn verify_fd_private_regular(fd: libc::c_int, expected_len: u64) -> Result<(), ShmError> {
    // SAFETY: `fd` is a valid open descriptor and `stat` is fully overwritten by `fstat`.
    let mut st: libc::stat = unsafe { std::mem::zeroed() };
    if unsafe { libc::fstat(fd, &mut st) } != 0 {
        return Err(ShmError::Io(format!(
            "fstat failed: {}",
            std::io::Error::last_os_error()
        )));
    }
    let is_reg = (st.st_mode & libc::S_IFMT) == libc::S_IFREG;
    let mode = st.st_mode & 0o777;
    if !is_reg || mode != 0o600 || st.st_uid != current_euid() {
        return Err(ShmError::Io(format!(
            "shm region failed privacy check (is_reg={is_reg}, mode={mode:o}, uid={})",
            st.st_uid
        )));
    }
    let size = u64::try_from(st.st_size).unwrap_or(0);
    if size != expected_len {
        return Err(ShmError::Io(format!(
            "shm region size mismatch: expected {expected_len}, got {size}"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use mtx_tensor::{AccessMode, ContiguousLayout};

    #[test]
    fn allocate_permissions_rw_and_cleanup() {
        let mut session = ShmSession::new().unwrap();
        let dir = session.dir().to_path_buf();
        let dir_meta = fs::symlink_metadata(&dir).unwrap();
        assert_eq!(dir_meta.mode() & 0o777, 0o700);

        let handle = session.allocate("buf0", 100).unwrap();
        assert_eq!(handle.capacity_bytes, 128);
        assert_eq!(handle.generation, 1);

        let reg_path = session.region_path("buf0").unwrap();
        let reg_meta = fs::symlink_metadata(&reg_path).unwrap();
        assert_eq!(reg_meta.mode() & 0o777, 0o600);
        assert_eq!(reg_meta.size(), 128);

        session
            .write_f32("buf0", handle.generation, 64, 3.25)
            .unwrap();
        assert_eq!(
            session.read_f32("buf0", handle.generation, 64).unwrap(),
            3.25
        );

        session.cleanup().unwrap();
        assert!(!reg_path.exists());
        assert!(!dir.exists());
    }

    #[test]
    fn stale_generation_and_lifecycle_guards() {
        let mut session = ShmSession::new().unwrap();
        let h1 = session.allocate("a", 64).unwrap();
        let h2 = session.allocate("b", 64).unwrap();
        assert_ne!(h1.generation, h2.generation);

        let bad_desc = TensorDescriptor::new_contiguous_f32(
            "a",
            h2.generation,
            0,
            64,
            vec![4],
            ContiguousLayout::RowMajor,
            AccessMode::ReadWrite,
        )
        .unwrap();
        assert_eq!(
            session
                .validate_descriptor(&bad_desc)
                .unwrap_err()
                .status_code(),
            StatusCode::ErrStaleGeneration
        );

        session.mark_mapped("a", h1.generation).unwrap();
        session.mark_executing("a", h1.generation).unwrap();
        assert_eq!(
            session
                .write_f32("a", h1.generation, 0, 1.0)
                .unwrap_err()
                .status_code(),
            StatusCode::ErrStateViolation
        );
        assert_eq!(
            session
                .remove_region("a", h1.generation)
                .unwrap_err()
                .status_code(),
            StatusCode::ErrStateViolation
        );

        session.mark_released("a", h1.generation).unwrap();
        session.mark_acknowledged("a", h1.generation).unwrap();
        session.write_f32("a", h1.generation, 0, 2.5).unwrap();
        assert_eq!(session.read_f32("a", h1.generation, 0).unwrap(), 2.5);

        session.remove_region("a", h1.generation).unwrap();
        let h1_reused = session.allocate("a", 64).unwrap();
        assert!(h1_reused.generation > h2.generation);
        session.cleanup().unwrap();
    }
}
