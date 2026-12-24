# Transformer V0.1 — Implementation Prompt

**Project:** Multi-language Transformer (MTX)  
**Version:** V0.1  
**Repository:** `callmetechnophile/Fabric`  
**Target branch:** `docs/multilanguage-transformer-architecture`  
**Target base:** `main`  
**Related architecture:** `docs/transformer/architecture.md`  
**Status:** Implementation specification; no implementation is implied by this document.

---

## 1. Execution objective

Use this document as the authoritative implementation brief for the MTX V0.1 research project. Implement the smallest testable foundation for a CPU encoder-decoder transformer whose subsystems are written in Rust, Fortran, and Julia and interoperate through a versioned C-compatible ABI.

Do not merely produce another plan. Inspect the repository, establish its current conventions, implement the scoped deliverables, run the available validation, review the diff, and report evidence. If a required toolchain or runtime is unavailable, record the blocker precisely and do not simulate successful execution.

The existing architecture document is the design reference. This prompt defines the execution task. Keep both separate from FABRIC language/compiler semantics and its existing R0–R6 roadmap.

## 2. Repository and scope constraints

1. Work only in `callmetechnophile/Fabric`.
2. Preserve existing FABRIC source, compiler behavior, tests, documentation, and roadmap.
3. Place MTX work in a clearly isolated `transformer/` or repository-approved equivalent directory. Do not mix MTX implementation files into FABRIC compiler modules.
4. Inspect the repository before editing. Follow existing naming, formatting, build, and test conventions where compatible with this specification.
5. Do not rewrite unrelated files, reorganize the repository, or introduce unrelated dependencies.
6. Do not claim a subsystem is implemented unless its source, build integration, and tests exist.
7. Do not merge the pull request.

## 3. Frozen V0.1 technical decisions

| Area | Decision |
|---|---|
| Runtime and build coordinator | Rust |
| Numerical kernels | Fortran |
| Specialized/experimental kernels | Julia |
| Interoperability | Versioned C-compatible MTX ABI |
| Assembly | Optional and evidence-driven |
| Initial Fortran compiler | GFortran |
| Julia execution | Embedded Julia runtime |
| Rust compiler | rustc / Cargo |
| Linker | GNU ld or LLVM lld |
| Platform | Linux x86-64 |
| Object format | ELF64 |
| Calling convention | System V AMD64 ABI |
| Tensor allocation owner | Rust |
| Tensor precision | FP32 |
| Hardware | CPU |
| Model | Small encoder-decoder transformer |
| Initial ABI namespace | MTX |

Do not silently change these decisions. If repository evidence makes a decision infeasible, document the evidence and propose the smallest compatible adjustment before changing the architecture.

## 4. Language responsibilities

### Rust
Rust is the application runtime and build coordinator. It owns:
- Build orchestration and dependency discovery.
- Tensor allocation, metadata, and lifetime.
- Runtime initialization and shutdown.
- Kernel registry and dispatch.
- Execution scheduling and transformer graph orchestration.
- Error translation at ABI boundaries.
- Training loop, optimizer coordination, and checkpoint orchestration as those stages are implemented.

Use Cargo and rustc. Exposed ABI types must use C-compatible layouts such as `#[repr(C)]`. Never expose Rust-native references, `String`, `Vec`, trait objects, or compiler-specific layouts directly across the ABI.

### Fortran
Fortran supplies the initial numerical kernels. Use GFortran first and `ISO_C_BINDING` with `BIND(C)`. Use explicit interoperable scalar types, dimensions, strides, and buffer pointers. Do not expose assumed-shape arrays or compiler-specific descriptors as if they were C ABI types.

### Julia
Julia supplies specialized and experimental kernels. Integrate through the Julia runtime and documented C-callable entry points, using the supported embedding API and `@ccallable`/PackageCompiler mechanisms where appropriate. Julia normally JIT-compiles specialized methods through its LLVM-based compiler; do not assume every Julia module can be emitted as an ordinary standalone object file. Keep the runtime alive for the duration of Julia-backed execution and respect the selected Julia version's rooting, threading, and lifecycle requirements.

### Assembly
Do not add assembly merely to connect the languages. The C ABI already defines ordinary calling conventions. Add assembly only for a demonstrated adapter or profiled CPU-specific optimization, with tests and benchmark evidence.

## 5. ABI contract

Create or refine a language-neutral MTX ABI specification and corresponding header/bindings. The ABI must define:
- Stable symbol names with an `mtx_` prefix.
- System V AMD64 calling convention on Linux x86-64.
- Fixed-width integer and floating-point types.
- Structure size, alignment, field order, and field meaning.
- Tensor rank, dimensions, strides, dtype, capacity, and alignment.
- Pointer nullability, aliasing, mutability, and call lifetime.
- Ownership and allocation/deallocation rules.
- Status codes and error propagation.
- ABI major/minor version negotiation.

The proposed tensor descriptor in `docs/transformer/architecture.md` is a starting point, not permission to omit contract details. Before using it in executable code, define maximum rank, overflow behavior, allowed aliasing, nullability, alignment, and the precise meaning of flags. Prefer fixed-width integer fields over implementation-defined enum layout.

All exported functions must return a defined MTX status. Rust panics, Julia exceptions, and Fortran failures must be contained within their own language boundary; no exception or unwind may cross the ABI.

## 6. Memory and tensor rules

- Rust allocates and frees primary tensor buffers.
- Fortran and Julia receive borrowed pointers for the duration of synchronous calls in V0.1.
- Foreign code must not free Rust-owned buffers or retain borrowed pointers after return.
- Every kernel validates rank, dimensions, strides, dtype, capacity, and alignment before accessing memory.
- Strides are explicit and measured in elements unless the ABI states otherwise.
- Do not assume contiguous storage or identical default array order across languages.
- Input mutation and output aliasing must be specified per function.
- No hidden ownership transfer or asynchronous retention is allowed in V0.1.
- Do not claim zero-copy unless the implementation and measurements demonstrate that no temporary allocation, conversion, or copy occurs.

## 7. Initial implementation milestones

Implement in the following order. Keep each milestone independently buildable and testable.

### M0 — Repository inspection and build baseline
- Inspect repository structure, build scripts, CI, compiler versions, and test conventions.
- Record available Rust, GFortran, Julia, linker, and ELF inspection tool versions.
- Establish a baseline by running relevant existing tests without changing FABRIC behavior.
- Add an isolated MTX directory and concise project-level build instructions.

**Acceptance:** Existing FABRIC tests remain unchanged and pass where the environment permits; toolchain availability and baseline results are recorded.

### M1 — ABI definition and conformance
- Define the MTX ABI header and status codes.
- Define the tensor descriptor and all layout/ownership semantics.
- Add Rust and Fortran representations of the ABI types.
- Add Julia-side declarations or wrappers required by the selected runtime integration.
- Add layout checks for structure size, alignment, and field offsets.
- Add tests for invalid ABI versions and invalid descriptors.

**Acceptance:** Rust and Fortran agree on the ABI layout; Julia binding assumptions are documented and tested to the extent supported by the installed runtime.

### M2 — Rust ↔ Fortran vertical slice
- Build a minimal Fortran shared library with one deterministic numerical operation, such as vector addition.
- Export it with `BIND(C)` and MTX-prefixed symbols.
- Call it from Rust through the declared ABI.
- Validate input pointers, lengths, output capacity, and status codes.
- Add a Rust reference implementation and compare numerical output.

**Acceptance:** A reproducible Linux x86-64 build invokes the Fortran kernel from Rust and passes correctness and invalid-input tests.

### M3 — Rust ↔ Julia vertical slice
- Initialize and shut down the selected Julia runtime from the Rust host using a supported embedding strategy.
- Expose one deterministic Julia kernel through a C-callable entry point.
- Call it from Rust using the MTX ABI.
- Contain Julia exceptions and translate them into MTX status codes.
- Test repeated calls and controlled shutdown.
- Document runtime packaging and startup/compilation behavior.

**Acceptance:** The host initializes Julia, invokes the exported function, receives validated output/status, and shuts down without relying on unsupported object-file assumptions.

### M4 — Shared tensor interoperability
- Pass Rust-owned tensor memory to both Fortran and Julia using the same descriptor.
- Test contiguous and strided tensors, bounds, capacity, dtype, alignment, and aliasing.
- Prove borrowed-buffer lifetime behavior with tests and documentation.
- Use sanitizers or runtime diagnostics where supported.

**Acceptance:** Both language kernels operate on validated Rust-owned buffers without violating ownership or lifetime rules.

### M5 — Initial transformer kernels
Only after M0–M4 are stable, add the smallest useful FP32 kernel set:
- Matrix multiplication or a documented BLAS-backed implementation.
- Reductions and softmax.
- Layer normalization.
- Attention primitives, including causal masking where needed.
- Feed-forward operations.

Keep a simple trusted reference implementation for numerical comparison. Avoid duplicating kernels without a clear baseline, experiment, or measured optimization purpose.

**Acceptance:** Each kernel has deterministic tests against a reference with operation-appropriate absolute and relative tolerances.

### M6 — Transformer forward path
Implement the small CPU encoder-decoder forward path:
- Token embeddings and positional encoding.
- Encoder self-attention.
- Decoder masked self-attention.
- Encoder-decoder cross-attention.
- Feed-forward blocks.
- Residual connections and normalization.
- Output projection and loss.

Rust coordinates graph/execution state; Fortran provides baseline numerical kernels; Julia is used only for explicitly selected experimental kernels.

**Acceptance:** A small deterministic input produces outputs and loss matching the reference within documented tolerances.

### M7 — Training and optimization
Only after forward correctness:
- Implement backward operations and gradient accumulation.
- Implement optimizer updates.
- Add checkpoint save/restore.
- Run a controlled training experiment.
- Profile kernel latency, ABI overhead, Julia initialization/compilation, allocation/copy costs, memory use, and end-to-end throughput.
- Compare with a Rust reference baseline and record exact hardware, compiler versions, flags, shapes, warm-up policy, and repeated-run statistics.

**Acceptance:** Gradients and updates are validated, checkpoint round-trip passes, and a controlled training run completes. No performance claim without reproducible evidence.

## 8. Build and toolchain requirements

The Rust coordinator may invoke existing compilers and linkers; it must not pretend to compile all languages itself.

- Rust: Cargo/rustc.
- Fortran: GFortran initially; evaluate Flang only after a baseline.
- Julia: embedded runtime and supported Julia deployment tooling.
- Assembly, if justified: GNU assembler.
- Linker: GNU ld or LLVM lld.
- Inspection: `readelf`, `nm`, and `objdump`.

Record compiler/runtime versions and flags. Validate symbol exports/imports and inspect ELF artifacts. Do not assume the three language compilers share an IR or identical optimization behavior.

Julia deployment must explicitly use embedded runtime integration for V0.1. Document required shared libraries, runtime search paths, initialization order, shutdown, and packaging. A system image may be evaluated later, but do not change the frozen strategy without evidence and an explicit decision.

## 9. Testing requirements

At minimum, add:
- ABI layout and version tests.
- Rust ↔ Fortran call tests.
- Rust ↔ Julia runtime and call tests.
- Status/error propagation tests.
- Null pointer, invalid rank, invalid dtype, insufficient capacity, and alignment tests.
- Contiguous and strided tensor tests.
- Ownership/lifetime and aliasing tests.
- Numerical tests for every implemented kernel.
- Attention mask and forward-path tests before claiming transformer correctness.
- Gradient, optimizer, and checkpoint tests before claiming training support.
- Build/link/symbol inspection checks.

Use tolerances appropriate to FP32 and the operation. Do not require bitwise equality across different compilers or reduction orders. Tests must be deterministic where possible and document seeds and shapes.

## 10. Engineering constraints

- Prefer coarse-grained ABI calls; avoid fine-grained calls for individual scalar operations.
- Do not add GPU, distributed training, a custom compiler, a custom linker, or a custom calling convention in V0.1.
- Do not introduce hand-written assembly without profiling evidence.
- Do not add speculative abstractions or broad framework dependencies.
- Do not change FABRIC grammar, type system, IR, compiler pipeline, or R0–R6 roadmap.
- Do not report zero-copy, native AOT Julia compilation, speedup, or training success without direct evidence.
- Clearly distinguish implemented, partially implemented, blocked, and planned features.

## 11. Required documentation

Keep `docs/transformer/architecture.md` as the architectural reference. Add or update implementation documentation only where it directly supports reproducibility:
- MTX build prerequisites and exact build/test commands.
- ABI contract and ownership rules.
- Julia runtime setup and packaging.
- Milestone status and known limitations.
- Reproducible benchmark methodology when benchmarks exist.

Do not replace the architecture document with this prompt. This prompt must remain a separate execution specification.

## 12. Pull request workflow

1. Work on branch `docs/multilanguage-transformer-architecture` for this documentation-only prompt addition. Do not create a second unrelated branch or PR.
2. Add this file at `docs/transformer/transformer-v0.1-implementation-prompt.md`.
3. Commit with message: `docs: add transformer v0.1 implementation prompt`.
4. Update the existing PR #16 against `main`; do not open a duplicate PR.
5. Keep the PR in draft state and do not merge.
6. Review the complete diff for accidental changes and verify the new file is present on the PR branch.
7. Report the commit SHA, PR URL, changed files, line/addition counts, and validation performed.
8. For any executable implementation in a later task, provide actual build/test output. Never invent test results. If Antigravity is unavailable, state that clearly and do not claim it executed the work.

## 13. Definition of done for this prompt-file task

- [ ] The complete prompt is committed to the specified path.
- [ ] The commit is on the existing feature branch.
- [ ] PR #16 includes the new file.
- [ ] The architecture document remains unchanged.
- [ ] No FABRIC compiler/source behavior is modified.
- [ ] The PR remains open, draft, and unmerged.
- [ ] The branch diff is reviewed and reported accurately.

**Final instruction:** Treat the architecture as a proposed design and this file as an execution specification. Implement only what the milestone scope and available toolchains support. Preserve the separation between MTX and FABRIC, and make every completion claim traceable to source changes and test evidence.
