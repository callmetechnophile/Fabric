# MTX — Mathematical Engine for Transformer (V0.1)

Isolated numerical-computing runtime implementing the canonical architecture in
[docs/transformer/math-engine-v0.1-spec.md](../docs/transformer/math-engine-v0.1-spec.md).

This directory is intentionally isolated from FABRIC compiler semantics and the R0–R6 compiler roadmap.

## Active Milestones

- **ME0:** Repository and toolchain baseline (Debian 13 WSL2, Rust `1.100.1`, Julia `1.11.9`; `gfortran` pending sudo apt install — blocks ME2, not ME1).
- **ME1:** Tensor descriptor, `/dev/shm` shared-memory lifecycle, versioned length-delimited JSON control protocol over `AF_UNIX`, and Rust ↔ Julia transport with integration tests.

## Storage & Toolchain Environment (Debian 13 WSL2)

To keep all toolchains, caches, and build outputs under `D:\Packages` (`/mnt/d/Packages`):

```bash
export RUSTUP_HOME=/mnt/d/Packages/rustup-linux
export CARGO_HOME=/mnt/d/Packages/cargo-linux
export CARGO_TARGET_DIR=/mnt/d/Packages/cargo-target-linux/mtx
export JULIA_BIN=/mnt/d/Packages/julia/julia-1.11.9/bin/julia
export JULIA_DEPOT_PATH=/mnt/d/Packages/julia-depot
export MTX_JULIA_BIN="$JULIA_BIN"
```

Note: Do not place `/dev/shm` regions or Unix domain sockets on `/mnt/d` (WSL 9p/drvfs); MTX uses `/dev/shm/mtx-<pid>-<nonce>` for shared memory and `/run/user/$UID/mtx-<pid>-<nonce>` (falling back to `/tmp/mtx-<pid>-<nonce>`) for Unix domain sockets.

## Build & Test Commands

From `/mnt/d/fabric/transformer` inside Debian WSL2:

```bash
# 1. Instantiate pinned Julia dependencies (first run)
"$JULIA_BIN" --project=julia -e 'using Pkg; Pkg.instantiate()'

# 2. Rust formatting, lint, unit tests, and Rust↔Julia integration tests
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# 3. Julia worker unit tests
"$JULIA_BIN" --project=julia julia/tests/runtests.jl
```

## Layout (ME0–ME1 only)

```text
transformer/
├── Cargo.toml
├── README.md
├── abi/
│   ├── status_codes.md
│   ├── tensor_descriptor.md
│   └── protocol.md
├── rust/
│   ├── tensor/          # mtx-tensor: descriptor, layout, overflow-safe validation
│   ├── shared_memory/   # mtx-shm: /dev/shm lifecycle, generation IDs, audited libc mmap
│   ├── protocol/        # mtx-protocol: versioned length-delimited JSON over UDS
│   └── host/            # mtx-host: worker process lifecycle & integration tests
└── julia/
    ├── Project.toml
    ├── Manifest.toml
    ├── worker/          # long-lived Julia worker (protocol, tensor_view, main)
    └── tests/           # standalone Julia worker unit tests
```
