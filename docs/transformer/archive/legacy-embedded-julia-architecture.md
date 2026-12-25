# Multi-Language Transformer Architecture

**Document:** `docs/transformer/architecture.md`  
**Version:** 0.1.0  
**Status:** Proposed architecture — not yet implemented  
**Target:** Linux x86-64, ELF64, System V AMD64 ABI  
**Workload:** Small CPU encoder-decoder transformer  
**Initial numerical type:** FP32

> **Repository boundary:** This document specifies a transformer research project hosted in the FABRIC repository. It does not redefine the FABRIC programming language, its compiler architecture, or its R0–R6 roadmap. The transformer runtime and its interfaces are separate from FABRIC compiler implementation.

---

## 1. Objective

Build a transformer system whose subsystems are implemented in Rust, Fortran, and Julia. Each language retains its own compiler and code-generation pipeline. A shared, versioned C-compatible Application Binary Interface (ABI) defines how compiled components exchange calls and data. Assembly may provide narrowly scoped adapters or CPU-specific routines when a measured requirement justifies them.

The system must provide:

- Independent compilation of language-specific modules.
- Cross-language function calls through a documented ABI.
- Shared tensor buffers with explicit ownership and lifetime rules.
- Native linking and a controlled runtime lifecycle.
- Numerically validated forward and backward computation.
- Reproducible CPU training and performance measurements.

### 1.1 Core principle

**Three language toolchains, one binary interoperability contract, and one coordinated transformer runtime.**

A C-compatible ABI specifies binary calling and data-layout rules. It does not require the bridge or numerical implementation to be written in C.

### 1.2 V0.1 non-goals

- Replacing rustc, GFortran/Flang, or the Julia compiler.
- Building a new general-purpose compiler or linker.
- GPU or accelerator execution.
- Distributed training.
- JIT compiler development.
- A custom calling convention.
- Hand-written assembly for every kernel.
- Production-scale serving or deployment.

---

## 2. System architecture

```mermaid
flowchart TB
    CFG[Model and Build Configuration] --> DRIVER[Rust Build Coordinator]
    DRIVER --> GRAPH[Module and Dependency Analysis]
    GRAPH --> ABI[ABI Contract Validation]
    ABI --> TOOLS[Language Toolchain Invocation]

    TOOLS --> F[Fortran Compiler: GFortran / Flang]
    TOOLS --> J[Julia Compiler and Runtime]
    TOOLS --> R[Rust Compiler: rustc]

    F --> FO[Fortran Native Library]
    J --> JO[Julia Runtime / Compiled Methods]
    R --> RO[Rust Runtime and Native Modules]

    FO --> CONTRACT[Versioned C-Compatible ABI]
    JO --> CONTRACT
    RO --> CONTRACT

    CONTRACT --> ASM[Optional Assembly Adapters]
    ASM --> LINK[System Linker and Runtime Packaging]
    LINK --> EXE[Transformer Application]

    EXE --> RT[Rust Execution Runtime]
    RT --> TENSOR[Tensor and Memory Manager]
    RT --> DISPATCH[Kernel Dispatcher]
    RT --> TRAIN[Autograd and Training Engine]
```

### 2.1 Subsystem ownership

| Subsystem | Primary implementation | Responsibility |
|---|---|---|
| Build coordination | Rust | Discover modules, invoke toolchains, validate build artifacts, link |
| Runtime orchestration | Rust | Lifecycle, scheduling, dispatch, error handling |
| Tensor allocation and ownership | Rust | Allocate buffers, manage lifetime and metadata |
| Numerical kernels | Fortran | Initial production-oriented CPU kernels |
| Specialized/experimental kernels | Julia | Kernel research, specialization, numerical experiments |
| ABI contract | Language-neutral specification | Function signatures, data layout, ownership, versioning |
| Low-level adapters | Assembly, only if required | Specific ABI adaptation or measured CPU-specific routines |
| Linking | GNU ld or LLVM lld | Resolve native symbols and produce executable/shared libraries |

The Rust component is a **build coordinator and runtime**, not a new compiler for Fortran or Julia. Each source language is compiled by its own toolchain.

---

## 3. Language responsibilities

### 3.1 Rust — runtime and coordination

Rust owns:

- Build coordination and module dependency analysis.
- Tensor allocation, metadata, and memory ownership.
- Runtime initialization and shutdown.
- Kernel registry and dispatch.
- Execution scheduling.
- Computational graph and autograd orchestration.
- Gradient accumulation coordination.
- Optimizer and training loop.
- Checkpoint save/restore.
- Diagnostics and error translation.

Use `rustc` and Cargo. Exported functions use `extern "C"` and C-compatible representations such as `#[repr(C)]`. No Rust references, trait objects, strings, vectors, or other Rust-specific layouts cross the ABI boundary directly.

### 3.2 Fortran — numerical kernels

Fortran initially implements:

- Matrix multiplication or wrappers around an established BLAS implementation.
- Softmax and reductions.
- Layer normalization.
- Activation functions.
- Attention-related numerical kernels.
- Selected backward kernels.

Use GFortran first; evaluate LLVM Flang after a reproducible baseline exists. Interoperability uses `ISO_C_BINDING`, `BIND(C)`, interoperable scalar kinds, and explicit buffer contracts.

Do not expose assumed-shape arrays or compiler-specific derived types as if they were automatically C-compatible. Use interoperable declarations and explicit dimensions/strides.

### 3.3 Julia — specialized and experimental kernels

Julia implements:

- Experimental attention variants.
- Alternative normalization algorithms.
- Specialized numerical kernels.
- Algorithm prototyping and comparisons.

Julia's compiler uses LLVM-based code generation and normally JIT-compiles specialized methods at runtime. V0.1 therefore uses Julia runtime integration rather than assuming every Julia source module becomes a conventional standalone object file.

The Rust host initializes and manages the Julia runtime, then calls exported C-callable entry points. Investigate Julia's embedding API, `@ccallable`, and PackageCompiler/system-image options for deployment. The runtime must remain alive while Julia-managed functionality is in use.

### 3.4 Assembly — optional low-level layer

Assembly is not the primary language bridge. The C ABI already defines ordinary argument passing, return values, stack rules, and register preservation.

Use assembly only for a demonstrated requirement, such as a specialized adapter or profiled CPU instruction sequence. Prefer compiler-generated calling-convention handling and vectorization until measurements justify hand-written assembly.

Initial assembler preference: GNU assembler (GAS), consistent with the GNU/Linux toolchain.

---

## 4. Compiler and build pipeline

### 4.1 Toolchain responsibilities

| Toolchain | Input | Role |
|---|---|---|
| `rustc` / Cargo | Rust source | Compile runtime and coordinator |
| GFortran / Flang | Fortran source | Produce native objects/libraries |
| Julia compiler | Julia source/methods | Specialize and generate native code through Julia runtime |
| LLVM tools | Supported IR/object artifacts | Inspection and selected tooling |
| GAS | Assembly source | Assemble optional routines |
| GNU ld / LLVM lld | Objects and libraries | Native linking |
| `readelf`, `nm`, `objdump` | ELF artifacts | Inspect symbols, sections, relocations, instructions |

Do not assume that the three compilers share an intermediate representation or identical optimization semantics. Their interoperability boundary is the ABI.

### 4.2 Build sequence

1. Read build configuration and pinned toolchain versions.
2. Discover Rust, Fortran, and Julia modules.
3. Construct and validate the module dependency graph.
4. Validate declared ABI versions and function contracts.
5. Compile Rust modules with rustc/Cargo.
6. Compile Fortran modules with GFortran or Flang.
7. Prepare the Julia package, runtime, and exported entry points.
8. Assemble optional GAS sources.
9. Inspect required exported and imported symbols.
10. Link compatible native objects and libraries.
11. Package Julia runtime dependencies and runtime search paths.
12. Run ABI, numerical, and transformer tests.

The coordinator may invoke existing compilers and linkers. It must not be described as generating machine code for all three languages itself.

### 4.3 Julia deployment constraint

Julia's JIT behavior differs from conventional ahead-of-time object compilation. The build must explicitly choose and document a supported deployment mode:

- Embedded Julia runtime with runtime compilation; or
- A packaged Julia system image / deployment produced with supported Julia tooling.

V0.1 selects embedded runtime integration. Startup cost, runtime dependencies, method compilation, threading behavior, and packaging must be measured and documented. Do not claim that ordinary Julia methods can simply be linked as generic `.o` files.

---

## 5. C-compatible ABI

### 5.1 ABI platform contract

| Property | V0.1 value |
|---|---|
| Operating system | Linux |
| Architecture | x86-64 |
| Object format | ELF64 |
| Calling convention | System V AMD64 ABI |
| Endianness | Little-endian |
| Integer representation | Fixed-width integer types |
| Floating point | IEEE 754 |
| Initial tensor type | FP32 |
| ABI namespace | `MTX` (Multi-language Transformer) |

Use an MTX-specific symbol prefix. Do not reuse FABRIC compiler symbol names.

### 5.2 Contract requirements

The ABI defines:

- Stable exported symbol names.
- Function signatures and calling convention.
- Fixed-width scalar types.
- Structure field order, size, and alignment.
- Tensor dimensions and strides.
- Buffer capacity and mutation rules.
- Ownership and lifetime.
- Status codes and error behavior.
- ABI version negotiation.

No language-specific object representation crosses the boundary. Do not pass Rust `String`/collections, Julia arrays/objects, or compiler-specific Fortran descriptors directly unless an explicitly specified interoperable representation is used.

### 5.3 Illustrative ABI header

The following header is a specification surface. It does not require implementing the kernels in C.

```c
#ifndef MTX_ABI_H
#define MTX_ABI_H

#include <stdint.h>

#define MTX_ABI_MAJOR 1
#define MTX_ABI_MINOR 0

typedef int32_t MtxStatus;

#define MTX_SUCCESS                 0
#define MTX_INVALID_ARGUMENT        1
#define MTX_INVALID_DTYPE           2
#define MTX_BUFFER_TOO_SMALL        3
#define MTX_UNSUPPORTED_OPERATION   4
#define MTX_OUT_OF_MEMORY           5
#define MTX_RUNTIME_ERROR           6
#define MTX_ABI_MISMATCH            7

#define MTX_DTYPE_F32 1
#define MTX_DTYPE_F64 2
#define MTX_DTYPE_I32 3
#define MTX_DTYPE_I64 4

typedef struct MtxTensor {
    uint32_t abi_major;
    uint32_t struct_size;
    void *data;
    uint64_t capacity_bytes;
    const uint64_t *dimensions;
    const uint64_t *strides; /* strides measured in elements */
    uint32_t rank;
    uint32_t dtype;
    uint32_t device;
    uint32_t flags;
} MtxTensor;

MtxStatus mtx_matmul(
    const MtxTensor *a,
    const MtxTensor *b,
    MtxTensor *out
);

#endif
```

This is an initial contract proposal, not a frozen ABI. Before implementation, define nullability, maximum rank, alignment, permitted aliasing, mutability, integer overflow checks, and the exact meaning of each flag. Verify structure size, alignment, and field offsets in every language. Use fixed-width integer fields rather than relying on implementation-defined C enum layout.

### 5.4 Language bindings

| Language | Mechanism |
|---|---|
| Rust | `#[repr(C)]`, `extern "C"`, explicit pointer/length validation |
| Fortran | `ISO_C_BINDING`, `BIND(C)`, interoperable derived types |
| Julia | `@ccall`, `@ccallable`, `Ptr{C...}` and C-compatible scalar types |
| Assembly | System V AMD64 ABI symbols and register/stack rules |

All exported functions return an MTX status code. No panic, exception, or language runtime error may unwind through the ABI boundary.

---

## 6. Tensor memory and ownership

### 6.1 Ownership model

Rust owns primary tensor allocations in V0.1. Fortran and Julia receive borrowed buffers for the duration of a call unless a separate retain/release protocol is explicitly designed and tested.

Foreign modules must not free Rust-owned allocations, retain pointers beyond the call, access beyond the declared capacity, or mutate read-only inputs.

### 6.2 Tensor descriptor

The `MtxTensor` descriptor provides:

- Data pointer.
- Capacity in bytes.
- Rank.
- Dimensions.
- Strides in elements.
- Data type.
- Device identifier.
- ABI version and structure size.

Strides are mandatory. Do not assume every tensor is contiguous or that all three languages use the same default array order.

### 6.3 Memory rules

1. Rust allocates and deallocates primary buffers.
2. A borrowed pointer is valid only for the documented call lifetime.
3. Every operation validates rank, dimensions, strides, dtype, capacity, and alignment.
4. Mutation of inputs must be declared by the function contract.
5. Output buffers must have sufficient capacity.
6. No hidden ownership transfer is permitted.
7. Any asynchronous operation requires an explicit lifetime/retention protocol; V0.1 uses synchronous kernel calls.

### 6.4 Zero-copy claims

Passing the same pointer does not by itself prove zero-copy. A zero-copy claim requires evidence that the same allocation is used end-to-end and that no conversion, temporary buffer, or hidden copy is introduced. Measure memory traffic and inspect implementation paths before making the claim.

---

## 7. Runtime and dispatch

### 7.1 Runtime responsibilities

The Rust runtime owns initialization, Julia runtime lifecycle, tensor allocation, kernel dispatch, scheduling, error translation, cleanup, checkpointing, and shutdown.

### 7.2 Kernel registry

The runtime maps operation identifiers to implementations. For example:

| Operation | Initial implementation | Alternative |
|---|---|---|
| Matrix multiplication | Fortran / BLAS | Rust reference |
| Softmax | Fortran | Rust reference |
| Layer normalization | Fortran | Julia experiment |
| Attention variant | Fortran baseline | Julia experiment |
| Tensor allocation | Rust | None in V0.1 |

A Rust reference implementation is useful for correctness tests. Do not add automatic performance-based dispatch until reproducible benchmark data exists.

### 7.3 Julia lifecycle

The runtime follows a single controlled lifecycle:

`UNINITIALIZED → INITIALIZING → READY → EXECUTING → SHUTTING_DOWN → STOPPED`

Initialize Julia once per process unless a tested lifecycle design requires otherwise. Follow the selected Julia version's embedding, thread-affinity, garbage-collection rooting, and threading requirements. Do not pass unrooted Julia-managed objects across the ABI.

---

## 8. Transformer architecture

### 8.1 Model scope

V0.1 is a small CPU encoder-decoder transformer using FP32. The model includes:

- Token embeddings.
- Positional encoding.
- Encoder self-attention.
- Decoder masked self-attention.
- Encoder-decoder cross-attention.
- Feed-forward networks.
- Residual connections and normalization.
- Output projection and loss.
- Backpropagation and optimizer updates.

### 8.2 Initial language allocation

| Component | Owner |
|---|---|
| Model configuration and orchestration | Rust |
| Token embedding storage | Rust |
| Positional encoding | Fortran |
| Encoder/decoder attention kernels | Fortran baseline |
| Cross-attention kernels | Fortran baseline |
| Feed-forward numerical kernels | Fortran |
| Layer normalization | Fortran |
| Experimental attention/normalization | Julia |
| Tensor memory and execution graph | Rust |
| Autograd orchestration | Rust |
| Optimizer and training loop | Rust |
| Checkpointing | Rust |

This allocation is a starting hypothesis. Benchmark kernels and validate numerical behavior before treating it as permanent. Avoid duplicate implementations without a clear reference, experiment, or performance purpose.

### 8.3 Forward and backward execution

Rust controls execution order and graph state. Numerical kernels execute through the ABI. Forward-pass correctness does not establish training correctness: each backward kernel, gradient accumulation path, optimizer update, and checkpoint path requires independent tests.

---

## 9. Linking and packaging

The system linker combines compatible object files and shared libraries. It resolves symbols and relocations; it does not reconcile incompatible language object models.

V0.1 may use GNU ld or LLVM lld. The build coordinator must account for:

- Object and library dependencies.
- Symbol visibility and naming.
- Relocations and architecture compatibility.
- Runtime search paths.
- Julia runtime dependencies and initialization.
- Library load order and shutdown.

Illustrative output layout:

```text
build/
├── bin/
│   └── transformer
├── lib/
│   ├── libmtx_runtime.so
│   ├── libmtx_fortran.so
│   └── Julia runtime dependencies
├── objects/
├── metadata/
└── logs/
```

The exact Julia packaging layout depends on the chosen embedding and system-image strategy.

---

## 10. Error handling and ABI versioning

### 10.1 Error handling

Use status codes at every ABI boundary. Catch Rust panics and Julia exceptions inside their respective language boundaries and translate them to MTX errors. Fortran error conditions must also return status codes. Diagnostics may be exposed through a separate bounded string-buffer API; do not return language-managed strings.

### 10.2 Versioning

Initial proposed version: `MTX_ABI_MAJOR=1`, `MTX_ABI_MINOR=0`.

- Validate ABI major version during module initialization.
- Include structure size in extensible structures.
- Do not silently change field order, type, or meaning.
- Add compatible functions without changing existing signatures.
- Document alignment, padding, nullability, and ownership.
- Increment the major version for incompatible changes.
- Test compatibility across all supported compiler versions.

---

## 11. Testing and validation

### 11.1 ABI conformance

| Test | Acceptance condition |
|---|---|
| Rust ↔ Fortran | Calls succeed and outputs match reference |
| Rust ↔ Julia | Runtime initializes and C-callable entry point returns valid result |
| Fortran ↔ Julia | Both interoperate through the same ABI contract |
| Structure layout | Size, alignment, and offsets match |
| Symbol validation | Required exports/imports resolve |
| Error propagation | Invalid inputs return defined status codes |
| Version mismatch | Initialization rejects incompatible major versions |

### 11.2 Numerical validation

Begin with vector addition, matrix multiplication, reductions, softmax, layer normalization, attention, and feed-forward operations. Compare each language implementation with a simple trusted reference.

Use absolute and relative tolerances appropriate to the operation and FP32 precision. Do not require bitwise identity across different compilers, vectorization paths, or reduction orders.

### 11.3 Memory validation

Test contiguous and strided tensors, invalid ranks, insufficient capacity, alignment, null pointers, input/output aliasing, ownership, and lifetime. Use sanitizers and runtime diagnostics where supported.

### 11.4 Transformer validation

Validate attention masks, causal masking, cross-attention, forward outputs, loss, gradients, gradient accumulation, optimizer updates, checkpoint save/restore, and convergence on a controlled dataset.

### 11.5 Performance validation

Measure kernel latency, ABI call overhead, Julia initialization and compilation overhead, allocation cost, memory-copy cost, peak memory, CPU utilization, and end-to-end training throughput. Compare against a Rust reference baseline. Publish compiler versions, flags, CPU model, dataset, shapes, warm-up policy, and repeated-run statistics. No speedup claim is valid without reproducible evidence.

---

## 12. Technical risks

| Risk | Consequence | Mitigation |
|---|---|---|
| ABI structure mismatch | Memory corruption | Cross-language layout tests |
| Julia runtime complexity | Startup/deployment issues | Dedicated lifecycle and packaging tests |
| Incorrect pointer lifetime | Use-after-free | Rust-owned buffers and synchronous borrow contract |
| Array-order mismatch | Incorrect results | Explicit dimensions and strides |
| Excessive fine-grained calls | ABI overhead | Coarse-grained kernel calls |
| Symbol collisions | Link failures | MTX symbol prefix and visibility rules |
| Floating-point variation | Numerical differences | Operation-specific tolerances |
| Toolchain drift | Non-reproducible builds | Pin and record compiler versions |
| Duplicate kernels | Maintenance cost | Require reference/experiment/benchmark justification |

---

## 13. Development roadmap

### M0 — ABI specification
Define header, tensor descriptor, error codes, structure layout, ownership, lifetime, and versioning.  
**Gate:** layout and contract tests pass in Rust, Fortran, and Julia.

### M1 — Rust ↔ Fortran
Build a Fortran shared library and invoke numerical functions from Rust.  
**Gate:** validated numerical outputs and symbol resolution.

### M2 — Rust ↔ Julia
Embed/initialize Julia and call exported C-compatible Julia functions.  
**Gate:** repeatable initialization, invocation, error translation, and shutdown.

### M3 — Three-language tensor interoperability
Pass the same tensor allocation through the common descriptor and validate strides and ownership.  
**Gate:** all implementations operate on the same buffer without violating the lifetime contract.

### M4 — Assembly evaluation
Add an adapter only if a specific ABI or performance requirement is demonstrated.  
**Gate:** disassembly and tests prove correctness; benchmarks justify inclusion.

### M5 — Transformer forward pass
Implement embeddings, encoder, decoder, attention, feed-forward, and output projection.  
**Gate:** outputs match reference tests.

### M6 — Training
Implement backward operations, gradient accumulation, optimizer, and checkpointing.  
**Gate:** controlled training run completes and loss/gradients are validated.

### M7 — Optimization
Profile kernels, ABI overhead, memory, and end-to-end throughput.  
**Gate:** every optimization has reproducible evidence.

---

## 14. V0.1 definition of done

- [ ] Rust runtime and build coordinator compile.
- [ ] Fortran numerical library compiles independently.
- [ ] Julia runtime initializes and shuts down correctly.
- [ ] Rust invokes Fortran through the ABI.
- [ ] Rust invokes Julia through the ABI.
- [ ] Fortran and Julia satisfy the same ABI contract.
- [ ] ABI structure layout passes cross-language tests.
- [ ] Tensor ownership, strides, and lifetime tests pass.
- [ ] Numerical kernels pass reference comparisons.
- [ ] Assembly is either justified and tested or explicitly omitted.
- [ ] Native executable links and starts successfully.
- [ ] Transformer forward pass is validated.
- [ ] Backward pass and optimizer updates are validated.
- [ ] Controlled training run completes.
- [ ] Performance results and toolchain versions are recorded.

---

## 15. Frozen V0.1 decisions

| Area | Decision |
|---|---|
| Project boundary | Separate transformer research document in FABRIC repository |
| Runtime and build coordinator | Rust |
| Numerical kernels | Fortran |
| Experimental kernels | Julia |
| Interoperability | Versioned C-compatible MTX ABI |
| Assembly | Optional, evidence-driven |
| Fortran compiler | GFortran initially |
| Julia execution | Embedded Julia runtime |
| Rust compiler | rustc / LLVM |
| Linker | GNU ld or LLVM lld |
| Platform | Linux x86-64 |
| Binary format | ELF64 |
| Calling convention | System V AMD64 ABI |
| Tensor allocation owner | Rust |
| Numerical precision | FP32 |
| Hardware | CPU |
| Model | Small encoder-decoder transformer |

**Final constraint:** Preserve the independence of the three compiler toolchains. Rust coordinates the build and runtime; it does not replace the Fortran or Julia compiler. All cross-language data exchange follows the MTX ABI. Assembly remains optional. Implementation status must be reported from test evidence, not inferred from the existence of this architecture document.
