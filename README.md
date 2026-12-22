# FABRIC — GFL Versho
### Hybrid System-Level, Hardware-Description, and Assembly Language

**FABRIC** is the compiler and language research repository for **GFL Versho**, a proposed hybrid language intended to span system-level programming, hardware description, and assembly-level control within one coherent language and compilation model.

The objective is not to create another HDL wrapper or a thin syntax layer over existing compilers. GFL Versho is intended to define a unified language frontend and semantic foundation, then lower programs through a typed intermediate representation into virtual-machine bytecode and native machine code.

> **Project status:** Architecture and compiler research programme. The repository's phase documents define planned investigation and implementation gates. This README does not claim that the compiler, VM, native backend, or HDL synthesis flow is complete.

**Repository:** [github.com/callmetechnophile/Fabric](https://github.com/callmetechnophile/Fabric)

---

## Language objective

Modern software and hardware development often crosses several abstraction boundaries:

- System software describes data structures, algorithms, memory, concurrency, and operating-system interaction.
- Hardware description languages express structural and temporal hardware behaviour.
- Assembly exposes target-specific instruction and ABI details.

GFL Versho investigates a language model in which these domains can interoperate through explicit types, semantics, lowering contracts, and binary interfaces rather than being treated as unrelated source languages.

## Language domains

| Domain | Intended role |
|---|---|
| **SLL — System-Level Language** | High-level system logic, data types, control flow, memory and module composition |
| **HDL — Hardware Description Layer** | Hardware-oriented structures, signals, state, and cycle-aware descriptions |
| **ALL — Assembly-Level Language** | Explicit low-level operations and target-aware instruction control |

These are intended language domains. Their exact syntax, type rules, execution semantics, and hardware mapping require formal specification and validation.

## Proposed compiler architecture

```mermaid
flowchart TD
    S[SLL / HDL / ALL source] --> F[Unified lexer, parser, and frontend]
    F --> SEM[Semantic analysis and type system]
    SEM --> IR[Typed SSA intermediate representation]
    IR --> OPT[IR verification and optimization]
    OPT --> VM[Register-based bytecode backend]
    OPT --> NAT[Native code generation]
    VM --> VMR[Custom VM runtime]
    NAT --> OBJ[Target object code]
    OBJ --> LINK[System linker and platform ABI]
    VMR --> RUN[Program execution]
    LINK --> RUN
```

## Compiler design direction

The current research direction specifies the following architectural elements:

- **Custom frontend:** language parsing, diagnostics, source mapping, and semantic analysis owned by GFL.
- **Typed intermediate representation:** SSA-oriented IR with control-flow graphs, typed values, basic blocks, phi nodes or block arguments, and explicit memory operations.
- **IR verification:** structural and type invariants checked at compiler boundaries.
- **Optimization layer:** transformations operate on the typed IR rather than relying on source-level text rewriting.
- **Dual execution strategy:** register-based VM bytecode for a controlled runtime and native compilation for target execution.
- **Native backend:** custom x86-64 code generation as the initial native target.
- **Binary interoperability:** explicit ABI and object-format contracts for integration with system toolchains.

## Initial target and integration strategy

The initial native target is defined as:

- x86-64 Linux
- System V AMD64 ABI
- ELF64 object format
- External system linker during early development

The compiler is intended to be implemented in Rust and bootstrapped with the Rust toolchain. Existing compiler ecosystems are research and integration subjects; deep internal integration is the preferred strategy where technically feasible. Orchestration around external compiler tools is a bounded fallback, not the default architecture.

## Research and implementation phases

The repository's compiler programme is organized around staged evidence gates:

| Phase | Objective |
|---|---|
| R0 | Compiler archaeology, reproducible source builds, baseline pipeline studies, integration probes, ABI research, and feasibility decisions |
| R1 | Unified GFL frontend and semantic foundation |
| R2 | Rust compiler integration backend investigation/implementation |
| R3 | Julia compiler integration backend investigation/implementation |
| R4 | GFortran and Flang integration backend investigation/implementation |
| R5 | Unified GFL IR, lowering contracts, and binary runtime |
| R6 | Integrated platform validation and release gate |

Phase names describe planned work. A phase is not complete merely because its tracking document or pull request exists; implementation evidence, reproducible tests, and acceptance criteria are required.

## Explicitly deferred scope

The initial compiler programme does not claim:

- Self-hosting.
- GPU or accelerator backends.
- ARM64 or Windows native targets.
- JIT compilation.
- Distributed compilation.
- Production HDL synthesis or Verilog generation.
- Full hardware timing closure or physical-design capabilities.

These should be considered only after the core language semantics, IR, runtime, and initial native target are validated.

## Engineering principles

1. **Specify semantics before optimizing.** Language behaviour must be defined independently of backend implementation.
2. **Keep the IR typed and verifiable.** Lowering must preserve type and control-flow invariants.
3. **Treat ABI as an explicit contract.** Cross-language calls require tested calling conventions, data layout, symbol rules, and error behaviour.
4. **Measure integration cost.** Compiler internals are integrated only where stable interfaces and maintainable boundaries justify the coupling.
5. **Retain reproducible evidence.** Record upstream revisions, toolchains, host configuration, tests, logs, and performance measurements.
6. **Publish the supported subset honestly.** Unsupported semantics and backend limitations must be explicit.

## Current status and next gates

FABRIC is currently a compiler research and architecture programme. The next meaningful milestone is a reproducible R0 feasibility result: build and inspect the selected upstream compiler toolchains, map their internal pipelines, probe integration boundaries, and validate binary interoperability assumptions.

Only after that evidence gate should implementation scope be frozen for the unified frontend and IR.

**Engineering focus:** compiler construction · programming-language design · Rust · typed SSA IR · code generation · virtual machines · ABI design · hardware/software co-design
