# MTX ME0 — Repository and Toolchain Baseline

- **Repository:** `callmetechnophile/Fabric`
- **Branch:** `docs/multilanguage-transformer-architecture` (base commit `de8cc18db26ccfee09a644e70db577f9e3337063`)
- **Canonical specification:** [math-engine-v0.1-spec.md](math-engine-v0.1-spec.md)
- **Target platform:** Debian GNU/Linux 13 (trixie) 13.5 on WSL2 (`6.18.64.2-microsoft-standard-WSL2`, `x86_64`, 16 vCPU, 11 GiB RAM, 5.7 GiB `/dev/shm`)

## 1. Repository State & Architecture Reconciliation

- Working branch checked out cleanly at `de8cc18`.
- Existing files on this branch: `LICENSE`, `README.md`, `docs/transformer/README.md`, `docs/transformer/math-engine-v0.1-spec.md`, and archived superseded proposals under `docs/transformer/archive/`.
- **FABRIC compiler boundary:** No FABRIC compiler sources or R0–R6 tests exist on this branch; all MTX code lives strictly under `transformer/`.
- **Architecture decision:** Separate long-lived Julia worker process over Unix domain sockets + `/dev/shm` shared-memory data plane is already the canonical baseline in [README.md](README.md). Archived embedded-Julia proposals remain untouched.

## 2. Toolchain & Library Inventory

| Component | Status | Version / Location | Notes |
|---|---|---|---|
| `rustc` / `cargo` (Linux) | OK | `1.100.1` (`20ddd0171 2026-11-25`) at `/mnt/d/Packages/rustup-linux` | `CARGO_HOME=/mnt/d/Packages/cargo-linux`; default toolchain `stable-x86_64-unknown-linux-gnu` with `clippy` and `rustfmt` |
| `~/.rustup` (Linux) | Note | `1.100.1-x86_64-unknown-linux-gnu` (no default set) | Use `RUSTUP_HOME=/mnt/d/Packages/rustup-linux` |
| `rustc` / `cargo` (Windows) | OK | `1.100.0` | Not used for Linux target builds |
| `gcc` / `g++` | OK | Debian `14.2.0-19` | `/usr/bin/gcc`, `/usr/bin/g++` |
| GNU Binutils (`ld`, `nm`, `readelf`, `objdump`, `ldd`) | OK | `2.44` | Ready for ME2 ELF/ABI verification |
| `cmake` | OK | `3.31.6` | Ready for ME2 Fortran build |
| `pkg-config` | OK | `1.8.1` | Installed |
| `python3` | OK | `3.13.5` | Used for ME0 IPC/SHM probe |
| `git` | OK | `2.47.3` | Installed |
| `julia` | OK (verified) | `1.11.9` at `/mnt/d/Packages/julia/julia-1.11.9` | Installed user-local (SHA-256 verified, not in Debian trixie `apt`); `JULIA_DEPOT_PATH=/mnt/d/Packages/julia-depot` |
| `gfortran` | OK (verified) | `GNU Fortran (Debian 14.2.0-19) 14.2.0` (`4:14.2.0-1`) | `.deb` cached in `/mnt/d/Packages/apt-archives`; `BIND(C)` shared-lib + Julia `ccall` probe passed |
| `libopenblas-dev` | OK | `0.3.29+ds-3` (`pkg-config`: `0.3.29`) | Provides `libopenblas.so`, `libblas.so.3`, `liblapack.so.3` via `openblas-pthread` alternatives |
| `liblapack-dev` | OK | `3.12.1-6` | Installed alongside OpenBLAS |
| `file` | OK | `5.46` | ELF inspection verified |
| `strace` | OK | `6.13` | Syscall diagnostics available |
| `ninja-build` | Missing (optional) | `ninja-build` candidate `1.12.1-1` | Optional (`cmake` `3.31.6` + `make` already installed) |

## 3. Dependency Decisions

| Layer | Selection | Rationale |
|---|---|---|
| Rust serialization | `serde = =1.0.230`, `serde_json = =1.0.157` | Pre-cached in `/mnt/d/Packages/cargo-linux`; matches spec |
| Rust errors | `thiserror = =2.0.21` | Pre-cached, minimal |
| Rust shared memory | Direct audited `libc = =0.2.191` wrapper | Explicit minimal `unsafe` blocks for `open`/`ftruncate`/`fchmod`/`fstat`/`mmap`/`munmap`; no extra wrapper crate |
| Julia version | `1.11.9` | Selected over `1.12`/`1.13` to avoid known `Zygote.jl` compiler-internal friction in ME4 |
| Julia JSON | `JSON3.jl` (`= "1"`) | Pinned in `transformer/julia/Project.toml` + `Manifest.toml` |
| Julia SHM/IPC | Stdlib `Mmap`, `Sockets`, `Test` | Zero extra dependencies |

## 4. Linux IPC & Shared-Memory Validation Probe

Executed in Debian 13 WSL2 before implementation (all temporary files removed):

- `/dev/shm`: `tmpfs`, 5.7 GiB available, mode `1777`. Private directory (`0o700`) + `O_CREAT|O_EXCL|O_RDWR` file (`0o600`) + `mmap(MAP_SHARED, PROT_READ|PROT_WRITE)` cross-process write/read via `fork()` **PASSED** (`SHM_OK: mode=0o600 dir_mode=0o700`).
- `AF_UNIX` `SOCK_STREAM`: private directory under `/tmp` (`0o700`), socket mode `0o600`, client/server round-trip **PASSED** (`UDS_OK: mode=0o600`). `/run/user/1000` is also present.
- `/mnt/d` (WSL `9p`/drvfs) is **excluded** from shared-memory backing files and Unix domain sockets.

## 5. Fortran `BIND(C)` & Julia `ccall` Baseline Probe

Verified in Debian 13 WSL2 using a temporary `/tmp/mtx-me0-ftn-*` probe (removed on exit; no ME2 repo code added):

- Compiled a minimal `ISO_C_BINDING` / `BIND(C, name="mtx_probe_add")` shared library with `gfortran -shared -fPIC -O2 -Wall -Wextra`.
- `file` / `readelf -h`: `ELF 64-bit LSB shared object, x86-64, version 1 (SYSV)`.
- `nm -D --defined-only`: exported `T mtx_probe_add`.
- Julia `1.11.9` `Libdl.dlopen` + `ccall` returned `Float32(3.75)` (`JULIA_FORTRAN_BIND_C_OK: 3.75`).

All ME0 toolchain prerequisites (Rust `1.100.1`, Julia `1.11.9`, GFortran `14.2.0`, OpenBLAS `0.3.29`, LAPACK `3.12.1`, CMake `3.31.6`, GNU Binutils `2.44`, `file` `5.46`, `strace` `6.13`) are now verified and ready for ME2 authorization.
