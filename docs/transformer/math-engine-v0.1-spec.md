# MTX Mathematical Engine V0.1 — Implementation Specification and Execution Plan

**Project:** Multi-language Transformer (MTX)  
**Repository:** `callmetechnophile/Fabric`  
**Documentation branch:** `docs/multilanguage-transformer-architecture`  
**Architecture baseline:** `docs/transformer/architecture.md`  
**Version:** 0.1.0  
**Status:** Proposed implementation specification — no executable implementation is implied  
**Target:** Linux x86-64, ELF64, System V AMD64 ABI  
**Initial precision:** FP32  
**Initial hardware:** CPU only

> **Repository boundary:** MTX is an isolated numerical-computing/transformer project hosted in the FABRIC repository. This specification does not change FABRIC language semantics, compiler implementation, or the R0–R6 compiler roadmap.

---

## 1. Objective

Build the smallest testable mathematical engine required to implement and train a small encoder-decoder Transformer. The engine must:

1. Represent tensors with explicit shape, strides, dtype, capacity, and ownership.
2. Represent and execute mathematical operators.
3. Support forward computation and automatic differentiation.
4. Execute selected numerical kernels in Fortran.
5. Use Julia for mathematical composition and differentiation.
6. Use Rust for runtime coordination, allocation, lifecycle, and training orchestration.
7. Validate numerical results and gradients against independent references.

The engine is not a general-purpose tensor framework in V0.1. It is a deliberately small substrate for the MTX Transformer.

## 2. Architecture decisions and reconciliation

### 2.1 Language responsibilities

| Component | Owner | Responsibility |
|---|---|---|
| Runtime and orchestration | Rust | Process lifecycle, tensor allocation, shared-memory object lifecycle, request scheduling, data pipeline, checkpoints and training orchestration |
| Mathematical composition | Julia | Tensor-level mathematical functions, Transformer equations, forward composition and automatic differentiation |
| Numerical kernels | Fortran | Selected CPU kernels such as matrix multiplication, reductions, softmax and normalization |
| ABI contract | Language-neutral MTX specification | Stable types, layouts, status codes, ownership and versioning |

Julia owns the differentiable mathematical computation. Rust owns the application/runtime lifecycle. Fortran owns selected low-level numerical implementations. Do not duplicate responsibilities without a documented reference or benchmark reason.

### 2.2 Julia process model — proposed revision

The earlier architecture document proposed embedding Julia in the Rust process. The current mathematical-engine proposal selects a **separate, long-lived Julia worker process**.

Reasons:
- Isolates Julia runtime crashes and process-global state from the Rust host.
- Makes Julia startup and shutdown explicit.
- Avoids embedding and thread-affinity constraints in the Rust host.
- Allows a coarse-grained request protocol and a persistent Julia session.

Trade-offs:
- Process startup and IPC overhead.
- More complex shared-memory lifecycle and synchronization.
- A pointer in one process is never valid as a pointer in another process.

This is a proposed architecture revision. Before implementation, record it as an Architecture Decision Record and reconcile the conflicting embedded-runtime statement in `architecture.md`. Do not silently treat the old and new models as equivalent.

### 2.3 Data plane and control plane

V0.1 uses two distinct communication paths:

**Control plane:** Unix domain socket between Rust host and Julia worker. Use length-delimited JSON messages for operation requests, tensor metadata, completion status and diagnostics. The protocol is versioned and validates message sizes.

**Data plane:** Linux shared-memory-backed files created by Rust under a private directory on `/dev/shm`. Rust and Julia independently map the same object. The shared object name and byte offsets are transferred over the control plane; raw pointers are never transferred between processes.

Fortran kernels are loaded by the Julia worker as a native shared library. Julia passes a pointer to its own mapping of the shared-memory object to Fortran through the in-process MTX C-compatible ABI. Thus, the Fortran call receives a valid pointer in the Julia process.

Initial execution is synchronous and serialized. No asynchronous retention of borrowed buffers is allowed.

### 2.4 Data ownership

- Rust creates, sizes, initializes, tracks and ultimately removes shared-memory objects.
- Julia maps a shared-memory object for the duration of a request and releases its mapping before acknowledging completion.
- Fortran receives borrowed pointers from Julia and must not retain or free them.
- The Rust host must not recycle or unlink a region until the worker has completed the request and released its mapping.
- Every request carries a request ID and buffer generation ID to reject stale references.
- Shared-memory objects are private to the current user and use restrictive permissions.

A shared-memory mapping can appear at different virtual addresses in each process. Only the shared object identity and offsets are portable across the process boundary.

## 3. V0.1 scope

### Included

- FP32 tensor descriptors and shared-memory buffers.
- Rank 1–4 operations initially; descriptor supports rank up to 8.
- Explicit non-negative strides measured in elements.
- Rust ↔ Julia worker request/response protocol.
- Julia ↔ Fortran in-process calls using `ISO_C_BINDING` / `BIND(C)`.
- Reference implementations for numerical comparison.
- Matrix multiplication, elementwise arithmetic, reductions, softmax and layer normalization.
- A small differentiable operator set with tested backward rules.
- Scaled dot-product attention and a small encoder-layer forward pass after foundational gates pass.
- Deterministic unit, integration, numerical and gradient tests.

### Excluded

- GPU, accelerator and distributed execution.
- Dynamic shapes requiring runtime graph recompilation.
- Sparse tensors and quantized dtypes.
- Negative strides.
- Asynchronous kernel execution.
- Multi-worker parallel execution.
- A new general-purpose compiler, custom IR for FABRIC, custom linker or custom calling convention.
- Hand-written assembly absent benchmark evidence.
- Production-scale training or serving.

## 4. Mathematical model

### 4.1 Tensor descriptor

The logical tensor descriptor contains:

| Field | Type | Meaning |
|---|---|---|
| ABI major/minor | fixed-width integers | Contract compatibility |
| Region ID | fixed-size identifier | Shared-memory object identity |
| Generation | uint64 | Reject stale/recycled buffer references |
| Offset bytes | uint64 | Start of tensor data in the shared region |
| Capacity bytes | uint64 | Accessible region capacity |
| Rank | uint32 | Number of dimensions |
| Dimensions | uint64[rank] | Extent of each dimension |
| Strides | uint64[rank] | Stride in elements |
| Dtype | uint32 | V0.1 accepts FP32 |
| Access mode | uint32 | Read-only, write-only or read-write |
| Alignment | uint32 | Required base alignment |

The cross-process descriptor contains no process-local pointer. A separate in-process view may contain a pointer after the receiving process maps and validates the shared-memory region.

Initial limits:
- Maximum descriptor rank: 8.
- Initial tested operation rank: 1–4.
- Initial dtype: IEEE-754 FP32 only.
- Strides: non-negative, in elements.
- Base alignment: at least 64 bytes for owned tensor buffers.
- Dimension/stride arithmetic must be overflow-checked before address calculation.

For an element at indices (i_0,ldots,i_{r-1}), the element offset is:

[
o = sum_{k=0}^{r-1} i_k s_k
]

and the byte address within the mapped region is:

[
p = p_{base} + offset_{bytes} + o\cdot sizeof(FP32)
]

Every access must be proven to remain within `capacity_bytes`.

### 4.2 Memory layout

The descriptor is stride-aware. Contiguous row-major and column-major tensors are both representable. V0.1 must not silently reinterpret one layout as another.

- Rust allocation defaults to a documented contiguous layout.
- Julia and Fortran receive dimensions and strides explicitly.
- A kernel either supports the supplied strides or rejects the descriptor.
- No implicit layout conversion is permitted in a kernel wrapper.
- Any conversion or temporary allocation must be explicit and measured.

### 4.3 Core operator contract

Each operator defines:
- Input count and shape constraints.
- Output shape and dtype.
- Supported strides.
- Mutation and aliasing behavior.
- Numerical semantics.
- Forward implementation.
- Backward/gradient rule if differentiable.
- Error/status behavior.
- Reference test and tolerance.

Initial operator set:

| Operator | Forward definition | Initial owner |
|---|---|---|
| Add | C = A + B | Fortran kernel + Julia wrapper |
| Multiply | C = A elementwise-multiplied-by B | Fortran kernel + Julia wrapper |
| MatMul | C = A × B | Fortran/BLAS + Julia wrapper |
| Sum | y = sum(x[i]) | Fortran kernel + Julia wrapper |
| Softmax | y[i] = exp(x[i]) / sum(exp(x[j])) | Fortran kernel + Julia wrapper |
| LayerNorm | Normalize over configured feature axis | Fortran kernel + Julia wrapper |
| Transpose | Stride/dimension view transformation | Julia metadata operation |
| Attention | softmax((Q × transpose(K)) / sqrt(d_k)) × V | Julia composition + Fortran kernels |

For softmax, use a numerically stable implementation:

[
m=max_i x_i,qquad
y_i=rac{e^{x_i-m}}{sum_j e^{x_j-m}}
]

For LayerNorm, define the normalized axis, epsilon, population-variance convention and learnable scale/offset explicitly. V0.1 uses the last feature axis unless an operator argument says otherwise.

## 5. Automatic differentiation

### 5.1 Ownership

Julia owns the differentiable mathematical composition and gradient calculation. Use Julia's automatic-differentiation ecosystem with explicit, tested derivative rules for external Fortran operations.

Proposed initial stack:
- Julia `Zygote` for reverse-mode differentiation.
- `ChainRulesCore` for custom derivative rules around Fortran-backed operations.
- Julia `LinearAlgebra` as a trusted reference where appropriate.

Pin compatible package versions in `Project.toml` and `Manifest.toml`. Confirm API compatibility before implementation; do not assume mutation-heavy foreign calls are automatically differentiable.

### 5.2 Required gradient rules

For matrix multiplication (C=AB):

[
rac{partial mathcal L}{partial A}
=
rac{partial mathcal L}{partial C}B^T
]

[
rac{partial mathcal L}{partial B}
=
A^Trac{partial mathcal L}{partial C}
]

For softmax (y=softmax(x)), with upstream gradient (g):

[
rac{partial mathcal L}{partial x_i}
=
y_ileft(g_i-sum_j g_jy_jight)
]

For elementwise addition (C=A+B), both input gradients equal the upstream gradient, with reduction rules if broadcasting is later introduced. Broadcasting is out of scope for the first operator slice.

Each custom derivative rule must be checked using finite differences on small deterministic inputs. Forward correctness alone is insufficient.

### 5.3 Differentiability boundary

A Fortran call is opaque to Julia's AD system unless a derivative rule is registered. Every Fortran-backed differentiable operation must have:
1. A Julia wrapper with explicit shape and mutation contracts.
2. A ChainRulesCore rule.
3. Forward numerical tests.
4. Backward numerical tests.
5. Finite-difference gradient checks.

Do not put a non-differentiable Fortran operation inside a training path and claim end-to-end training support.

## 6. Runtime and protocol specification

### 6.1 Processes

**Rust host**
- Owns application lifecycle.
- Allocates and tracks shared-memory regions.
- Validates tensor metadata before dispatch.
- Sends requests and waits for completion.
- Coordinates training steps and checkpoints.
- Removes regions only after release acknowledgement.

**Julia worker**
- Starts once and remains alive across requests.
- Connects to the Rust host's Unix domain socket.
- Validates protocol and tensor descriptors.
- Maps requested shared-memory regions.
- Executes mathematical composition and AD.
- Calls Fortran shared-library functions through the local mapped pointer.
- Releases mappings before responding.

**Fortran library**
- Exposes coarse-grained `mtx_*` symbols using `BIND(C)`.
- Operates only on pointers valid in the Julia worker process.
- Does not own buffers or retain pointers.
- Returns explicit status codes.

### 6.2 Control messages

Use versioned length-delimited JSON messages. Every request/response includes:
- Protocol version.
- Request ID.
- Operation name.
- Tensor references (region ID, generation, offset, capacity, dimensions, strides, dtype, access).
- Operation parameters.
- Status code and bounded diagnostic text in responses.

The Rust side uses `serde`/`serde_json`; Julia uses a pinned JSON package such as `JSON3.jl`. Message length is bounded and checked before parsing. Reject unknown protocol major versions and malformed fields.

### 6.3 Synchronization

V0.1 permits one in-flight request per Julia worker. A request follows:

`ALLOCATED → MAPPED → EXECUTING → RELEASED → ACKNOWLEDGED`

The host must not mutate or recycle a buffer while the worker holds a mapping unless the request explicitly grants a non-overlapping access pattern. V0.1 uses exclusive access for mutable outputs and read-only access for inputs.

### 6.4 Failure handling

- Worker crash: host marks outstanding requests failed and does not reuse uncertain buffers until cleanup/restart recovery completes.
- Invalid descriptor: reject before kernel access.
- Kernel failure: return MTX status code; no exception crosses the ABI.
- Protocol mismatch: fail closed.
- Timeouts: mark request failed and perform controlled worker recovery.
- No raw pointer, language object, Julia array object, Rust reference, or Fortran descriptor is serialized across IPC.

## 7. Fortran kernel ABI

Use a C-compatible in-process ABI between Julia and Fortran. The ABI is not an instruction to implement the engine in C.

Requirements:
- `ISO_C_BINDING` and `BIND(C)`.
- Fixed-width interoperable scalar kinds.
- `C_PTR` for data pointers where appropriate.
- Explicit dimensions, strides and capacities.
- MTX-prefixed stable symbol names.
- Fixed-width status values.
- No assumed-shape array descriptors across the ABI.
- No Fortran allocation/deallocation of Rust-owned shared buffers.

First vertical slice: `mtx_f32_add` or a similarly small deterministic operation. Next: strided matrix multiplication. Use an established BLAS implementation when appropriate; do not write a naive GEMM and call it optimized.

## 8. Repository layout

Keep the current compiler sources and R0–R6 documentation unchanged. Proposed MTX layout:

```text
transformer/
├── README.md
├── Cargo.toml
├── rust/
│   ├── host/
│   ├── tensor/
│   ├── shared_memory/
│   ├── protocol/
│   └── trainer/
├── julia/
│   ├── Project.toml
│   ├── Manifest.toml
│   ├── worker/
│   ├── operators/
│   ├── autodiff/
│   └── reference/
├── fortran/
│   ├── CMakeLists.txt
│   ├── abi/
│   ├── kernels/
│   └── tests/
├── abi/
│   ├── protocol.md
│   ├── tensor_descriptor.md
│   └── status_codes.md
├── tests/
│   ├── unit/
│   ├── integration/
│   ├── numerical/
│   ├── gradients/
│   └── failure/
└── benchmarks/
    └── README.md
```

This is a proposed layout, not a mandate to create empty directories. Add only files required by the active milestone.

Documentation remains under `docs/transformer/`.

## 9. Milestones and execution plan

Milestones are sequential. Do not begin a later milestone while its dependency gate is failing.

### ME0 — Repository and toolchain baseline

Tasks:
- Inspect the repository and current MTX branch.
- Record Rust/Cargo, GFortran, Julia, CMake, linker and ELF-tool availability.
- Run existing relevant FABRIC tests without modifying compiler behavior.
- Create an architecture decision record for separate Julia worker vs embedded runtime.
- Reconcile architecture documentation before code implementation.
- Establish isolated `transformer/` workspace and build instructions.

Exit gate:
- Baseline recorded.
- Architecture decision approved and documents consistent.
- Existing FABRIC behavior remains unchanged.

### ME1 — Tensor descriptor and shared-memory transport

Tasks:
- Implement Rust tensor metadata and overflow-safe validation.
- Create and map shared-memory-backed regions.
- Implement generation IDs and lifecycle tracking.
- Implement Unix-domain-socket request/response protocol.
- Implement a minimal Julia worker that maps a region, validates metadata and writes a deterministic test pattern.
- Verify that Rust observes the worker's changes in the same shared-memory object.

Exit gate:
- Rust ↔ Julia shared-buffer integration passes.
- No pointer is sent between processes.
- Bounds, lifetime, permissions, stale-generation and worker-failure tests pass.

### ME2 — Julia ↔ Fortran kernel vertical slice

Tasks:
- Build a Fortran shared library using `BIND(C)`.
- Load it inside the Julia worker.
- Pass a pointer to Julia's local mapping into Fortran.
- Implement one deterministic FP32 operation.
- Compare output with a Julia reference.
- Verify status and invalid-input behavior.

Exit gate:
- Fortran operates on the mapped shared buffer from the Julia process.
- ABI symbols, types and errors are validated.
- No foreign pointer is retained after the call.

### ME3 — Core numerical operators

Implement in order:
1. Elementwise add and multiply.
2. Matrix multiplication.
3. Reductions.
4. Stable softmax.
5. Layer normalization.

For each operation:
- Define shape/stride support.
- Add a Julia reference.
- Add Fortran implementation or documented BLAS backend.
- Add forward tests and invalid-input tests.
- Add a gradient rule if it participates in differentiable computation.

Exit gate:
- Deterministic numerical tests pass for contiguous and selected strided layouts.
- FP32 absolute/relative tolerances are documented per operation.

### ME4 — Automatic differentiation

Tasks:
- Add Julia AD dependencies with pinned versions.
- Implement custom ChainRulesCore rules for foreign kernels.
- Validate gradients for matmul, softmax and LayerNorm.
- Compare analytic/AD gradients with finite differences.
- Test gradient accumulation and non-finite detection.

Exit gate:
- Gradient checks pass on deterministic small tensors.
- No opaque foreign operation remains in the tested gradient path.

### ME5 — Attention primitive

Implement:

`Attention(Q,K,V) = softmax((Q × transpose(K)) / sqrt(d_k) + mask) × V`

Tasks:
- Query/key score calculation.
- Scaling.
- Stable softmax.
- Optional additive mask, including causal mask.
- Value aggregation.
- Backward/gradient validation.

Exit gate:
- Forward results match a trusted Julia reference.
- Masked positions contribute zero probability.
- Gradients pass finite-difference checks.

### ME6 — Transformer mathematical blocks

Implement:
- Multi-head attention.
- Residual addition.
- Layer normalization.
- Feed-forward network.
- Encoder layer.
- Decoder masked self-attention.
- Encoder-decoder cross-attention.

Exit gate:
- Shape, numerical and gradient tests pass for a small deterministic configuration.

### ME7 — Training vertical slice

Implement:
- Output projection.
- Cross-entropy loss.
- Backward propagation through the full tested path.
- Optimizer update (initially AdamW or a simpler documented optimizer).
- One deterministic mini-batch training loop.
- Checkpoint round-trip.

Exit gate:
- Loss and gradients are finite.
- A tiny overfit dataset demonstrates loss reduction.
- Checkpoint save/restore reproduces model outputs within tolerance.
- Exact environment and commands are recorded.

### ME8 — Profiling and optimization

Measure separately:
- Rust allocation and shared-memory mapping overhead.
- IPC request/response latency.
- Julia worker startup and warm-up.
- Julia operator execution time.
- Fortran kernel time.
- Copy/temporary allocation volume.
- Peak memory.
- End-to-end throughput.

Only optimize measured bottlenecks. Do not claim zero-copy or speedup without evidence.

## 10. Validation strategy

### Tensor and memory tests
- Rank and dimension validation.
- Overflow in element-count and byte-count calculations.
- Contiguous row-major and column-major layouts.
- Non-contiguous positive strides.
- Offset and capacity bounds.
- Alignment.
- Read-only and mutable access.
- Stale generation IDs.
- Shared-memory cleanup after normal exit and worker crash.

### Protocol tests
- Valid request/response.
- Invalid JSON and oversized message.
- Unknown protocol version.
- Unknown operation.
- Request ID mismatch.
- Worker startup failure.
- Worker termination during request.
- Timeout and restart behavior.

### Numerical tests
- Compare against Julia reference implementations.
- Test small, rectangular and degenerate-but-valid dimensions.
- Use deterministic seeds.
- Record absolute and relative tolerances.
- Do not require bitwise identity across compiler/vectorization/reduction orders.

### Gradient tests
- Finite-difference checks on small tensors.
- Relative gradient error reported per operator.
- Test edge cases for softmax and normalization.
- Test gradients through the complete attention primitive.

### Build and ABI tests
- Inspect exported symbols with `nm`.
- Inspect ELF dependencies and architecture with `readelf`.
- Confirm Julia can load the Fortran shared library.
- Verify structure sizes, offsets and fixed-width types.
- Run sanitizer/diagnostic builds where supported.

## 11. Dependencies and toolchain policy

Initial candidates, to be confirmed by toolchain inspection:

| Layer | Candidate | Policy |
|---|---|---|
| Rust serialization | `serde`, `serde_json` | Pin versions |
| Rust errors | `thiserror` or standard errors | Keep dependency minimal |
| Rust shared memory | OS APIs via a small audited wrapper | Avoid unreviewed unsafe abstractions |
| Julia AD | `Zygote.jl` | Pin compatible version |
| Julia derivative rules | `ChainRulesCore.jl` | Pin compatible version |
| Julia JSON | `JSON3.jl` | Pin compatible version |
| Julia reference math | `LinearAlgebra` stdlib | Use as reference |
| Fortran | GFortran initially | Record compiler version and flags |
| Matrix multiplication | BLAS backend or measured Fortran kernel | Avoid premature custom GEMM |
| Build | Cargo + CMake/Make as needed | No new meta-build system without need |

No dependency version is frozen by this document. Confirm compatibility against the installed toolchains and lock exact versions in repository manifests.

## 12. Acceptance criteria and definition of done

V0.1 mathematical-engine foundation is complete only when:

- [ ] Architecture decision for separate Julia worker is recorded and all MTX docs agree.
- [ ] FABRIC compiler sources, tests and R0–R6 roadmap remain unchanged.
- [ ] Rust tensor descriptor validates dimensions, strides, offsets and capacity.
- [ ] Rust creates and owns shared-memory regions.
- [ ] Julia worker maps the same shared-memory object and returns verified changes.
- [ ] Control protocol is versioned, bounded and tested.
- [ ] Fortran library is loaded in the Julia process.
- [ ] Julia passes a valid local mapping pointer to a Fortran `BIND(C)` kernel.
- [ ] Forward numerical operators match reference implementations.
- [ ] Every differentiable foreign operation has a tested derivative rule.
- [ ] Attention forward and backward tests pass.
- [ ] Small encoder/decoder mathematical blocks pass.
- [ ] A tiny controlled training run completes with finite loss/gradients.
- [ ] Build, test and environment instructions are reproducible.
- [ ] Performance claims are supported by recorded measurements.

A documentation file, placeholder module, or successful compilation alone does not satisfy an acceptance criterion.

---

## 13. Antigravity execution prompt

Use the following prompt when implementation is authorized. It is intentionally limited to ME0–ME2; do not attempt the complete Transformer in one implementation pass.

### Role

Act as a senior systems and numerical-computing engineer. Implement the MTX mathematical-engine foundation in the existing repository while preserving all unrelated FABRIC compiler work.

### Repository

- Repository: `callmetechnophile/Fabric`
- MTX documentation: `docs/transformer/`
- Implementation root: `transformer/`
- Work branch: create a dedicated branch from the approved MTX documentation branch or the explicitly approved base.
- Do not modify `main` directly.
- Do not merge any pull request.

### Mandatory first actions

1. Inspect the entire repository tree, current branch, recent commits, existing tests and build conventions.
2. Read `docs/transformer/architecture.md`, `docs/transformer/transformer-v0.1-implementation-prompt.md`, and this specification.
3. Identify the conflict between embedded Julia in the earlier architecture and the separate Julia worker specified here.
4. Treat the separate worker as proposed, not silently approved. Implement only after the repository's architecture decision is consistent and authorized.
5. Record exact versions and availability of Rust, GFortran, Julia, CMake, linker and ELF inspection tools.
6. Run the existing relevant FABRIC test suite before editing and record the baseline.
7. Do not change FABRIC language/compiler source, tests, build configuration or R0–R6 roadmap.

### Implementation scope

Implement only ME0–ME2:

**ME0**
- Record the separate-worker architecture decision.
- Reconcile MTX docs.
- Create an isolated `transformer/` workspace and reproducible build/test instructions.
- Do not create placeholder modules for future features.

**ME1**
- Implement a Rust tensor descriptor with fixed-width fields, rank limits, explicit strides, capacity and overflow validation.
- Implement secure shared-memory region creation, mapping, generation tracking and cleanup.
- Implement a bounded, versioned Unix-domain-socket request/response protocol.
- Implement a minimal long-lived Julia worker that maps a shared region, validates the descriptor, writes a deterministic pattern and acknowledges release.
- Prove Rust observes the same shared-memory contents after the worker completes.
- Never serialize or transfer process-local pointers.

**ME2**
- Implement a minimal Fortran shared library using `ISO_C_BINDING` and `BIND(C)`.
- Load the library inside the Julia worker.
- Call a deterministic FP32 operation using a pointer to the Julia process's local mapping.
- Return explicit MTX status codes.
- Compare against an independent Julia reference.
- Validate malformed descriptors and invalid dimensions.

### Engineering requirements

- Rust owns shared-memory object creation and cleanup.
- Julia maps shared memory independently.
- Fortran receives only pointers valid in the Julia process.
- Borrowed pointers cannot outlive synchronous kernel calls.
- Validate rank, shape, strides, byte capacity, alignment and overflow before every access.
- Keep one in-flight request per Julia worker in this milestone.
- No GPU, distributed execution, assembly, custom compiler, custom linker or full Transformer implementation.
- Keep unsafe Rust code minimal and documented.
- Catch runtime errors inside each language; no exception or unwind crosses the ABI.
- Do not claim zero-copy, performance gains or training capability without evidence.

### Testing requirements

Add tests for:
- Descriptor layout and field validation.
- Dimension/byte-count overflow.
- Contiguous and non-contiguous positive strides.
- Offset/capacity bounds.
- Shared-memory write/read across Rust and Julia.
- Request framing, protocol version and malformed messages.
- Worker startup, shutdown and failure cleanup.
- Fortran symbol loading and ABI call.
- Numerical agreement with a reference implementation.
- Invalid input status propagation.

Run all applicable tests and report exact commands and outputs. If a toolchain is missing, record the blocker and do not fabricate results.

### Review and delivery

1. Inspect every changed file and the complete diff.
2. Confirm no FABRIC compiler or R0–R6 files changed.
3. Run formatting, linting, unit tests, integration tests and ABI inspection where available.
4. Record completed, partial, blocked and deferred items separately.
5. Report commit SHA, branch, changed files, test evidence and known limitations.
6. Open or update the intended draft PR only after review.
7. Never merge without explicit approval.

### Stop condition

Stop after ME2. Do not begin mathematical operator implementation, AD, attention or Transformer layers until ME0–ME2 acceptance gates pass and the next milestone is explicitly authorized.

---

## 14. Risks and unresolved engineering questions

| Risk | Mitigation |
|---|---|
| Shared-memory lifecycle bugs | Generation IDs, explicit state machine, failure cleanup tests |
| Julia worker startup overhead | Long-lived process; measure startup separately |
| Julia AD cannot see Fortran internals | Explicit ChainRulesCore derivative rules |
| Stride mismatch across languages | One descriptor contract and cross-language tests |
| Fortran ABI mismatch | `ISO_C_BINDING`, fixed-width fields, symbol/layout inspection |
| IPC overhead | Coarse-grained operations and shared-memory data plane |
| Runtime/package version drift | Pin toolchains and package manifests |
| Scope creep into compiler work | Isolated `transformer/` tree and protected FABRIC baseline |

Open decisions before implementation:
1. Approve the separate Julia worker architecture as a revision to the embedded-runtime proposal.
2. Confirm `/dev/shm`-backed files as the initial Linux shared-memory mechanism.
3. Confirm the initial Julia AD stack (`Zygote` + `ChainRulesCore`) after a minimal compatibility probe.
4. Confirm whether BLAS is available in the target environment or whether the first Fortran matmul should be a correctness-only kernel.

These decisions must be resolved by evidence or explicit approval before the relevant implementation milestone.
