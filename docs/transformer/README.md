# MTX Architecture

## Canonical implementation baseline

**The only active MTX V0.1 architecture is:**

- [MTX Mathematical Engine V0.1 Specification](math-engine-v0.1-spec.md)

This is the first implementation architecture and the authoritative specification for MTX development.

### Canonical system

- **Rust:** host runtime, tensor allocation, shared-memory ownership, IPC orchestration and training lifecycle.
- **Julia:** separate long-lived mathematical worker, mathematical composition and automatic differentiation.
- **Fortran:** numerical kernels called in-process by Julia through a stable `ISO_C_BINDING` / `BIND(C)` ABI.
- **Control plane:** versioned Unix-domain-socket protocol.
- **Data plane:** shared-memory tensor buffers. Process-local pointers are never transferred across processes.
- **Initial target:** CPU, FP32, stride-aware tensors.

## Archived proposals

Superseded MTX proposals are preserved under [archive/](archive/):

- [Legacy embedded-Julia architecture](archive/legacy-embedded-julia-architecture.md)
- [Legacy V0.1 implementation prompt](archive/legacy-v0.1-implementation-prompt.md)

Archived documents are historical references only. They are not implementation specifications and must not be used to override the canonical specification.

## Change control

Any future architecture change must:
1. Identify the limitation in the canonical baseline.
2. Provide technical evidence and alternatives.
3. Be recorded as a new Architecture Decision Record.
4. Update the canonical specification and this index.
5. Archive the superseded canonical revision without destroying its history.

MTX remains isolated from FABRIC compiler semantics and the R0–R6 compiler roadmap.
