# R0 Research Plan

## Research questions

For each compiler, determine:
1. Source-to-IR stages and exact implementation locations.
2. The best representation for a GFL integration boundary.
3. Required representation invariants.
4. Whether an external producer can construct or import the representation.
5. Whether native verification and optimization passes can process it.
6. Whether the module can reach native code generation and linking.
7. Runtime, language, target, and version assumptions.
8. Required source modifications or maintained forks.
9. Compatibility and maintenance cost of tracking upstream.

## Targets and hypotheses

### rustc
Trace AST, HIR/THIR, MIR construction, MIR validation/transformation, borrow checking/dataflow, and code generation. Test whether MIR can be constructed through a viable internal entry point without fabricating invalid Rust-specific compiler state. MIR is not assumed to be a stable, language-neutral external API.

### Julia
Trace parsing/lowering, lowered IR, inference, typed SSA IR, optimization, specialization, LLVM IR generation, and JIT/runtime dependencies. Test IR construction inside Julia's compiler environment. Account for method tables, type inference, world age, and runtime coupling.

### GFortran
Trace the Fortran frontend, internal trees, GENERIC lowering, GIMPLE construction, GIMPLE passes, RTL expansion, and GCC backend. Compare plugin, in-tree extension, and internal integration approaches. Account for GCC licensing and redistribution obligations before proposing a maintained fork or shipping modified components.

### Flang
Trace parsing, semantic analysis, parse-tree lowering, HLFIR/FIR, MLIR verification and pass management, FIR-to-LLVM lowering, and native code generation. Determine the dialects, semantic invariants, runtime calls, symbol conventions, and target configuration needed for valid FIR.

## Work packages

### R0.1 — Source acquisition and reproducibility
- Acquire upstream source repositories.
- Record exact commit SHA, branch, acquisition timestamp, submodules, build options, toolchain, and host environment.
- Build each target from source where practical.
- Keep separate build directories and logs.
- Never silently update a source tree during an experiment.

### R0.2 — Baseline pipeline reproduction
Compile the shared experiment suite using each target's native source language. Capture diagnostics, available IR dumps, optimized representations, assembly/object output, runtime results, and tool versions.

### R0.3 — Source archaeology
For each subsystem, record repository-relative paths, key types/functions, caller/callee path, IR object ownership/lifetime, pass registration/invocation, verifier rules, and runtime/target dependencies. Link evidence to the exact source revision.

### R0.4 — Internal integration probes
Attempt one minimal probe per target. Construct or import one simple function, run the target verifier, invoke a selected pass, emit native code, and execute it. Do not begin with a broad translator.

### R0.5 — Cross-engine ABI probe
After individual probes are understood, compile one component per engine and connect them through a small, versioned binary ABI. Test ownership, layout, errors, and linking. This validates execution interoperability separately from IR interoperability.

### R0.6 — Decision report
Score each target against the feasibility gates. Choose deep integration only where evidence supports it. Use orchestration as a boundary-specific fallback.

## Experiment discipline

- Use the same mathematical workload and inputs where semantics permit.
- Record compiler flags and optimization levels.
- Separate compile time from execution time.
- Warm up Julia before timing JIT-compiled code.
- Control thread counts to avoid oversubscription.
- Compare numerical outputs with documented tolerances.
- Preserve raw outputs and scripts.
- Run negative tests for invalid types, shapes, aliasing, and ABI misuse.

## Out of scope

Rewriting the four compilers; a complete GFL production frontend; GPU/distributed backends; HDL synthesis; replacing native code generators; self-hosting.
