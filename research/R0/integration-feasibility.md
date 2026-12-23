# R0 Internal Integration Feasibility Gates

## Decision labels

- **PASS:** reproducible prototype demonstrates the capability at the stated boundary.
- **PARTIAL:** works only with an in-tree patch, private API, restricted subset, or substantial compiler context.
- **FAIL:** a concrete technical blocker prevents the tested approach.
- **BLOCKED:** insufficient evidence or unavailable build capability; not a failure.
- **FALLBACK:** use orchestration at this boundary while retaining other successful deep integrations.

## Mandatory gates

| Gate | Requirement | Evidence |
|---|---|---|
| G1 — Construction/import | GFL or test producer can create/import target representation | Prototype and exact entry point |
| G2 — Verification | Target verifier accepts representation | Verifier output and invariant notes |
| G3 — Pass execution | At least one relevant native pass processes it | Pass trace and before/after IR |
| G4 — Code generation | Pipeline emits valid object or executable | Build logs and artifact |
| G5 — Correctness | Executable matches reference result | Test output and tolerances |
| G6 — Runtime compatibility | Runtime and ABI assumptions are explicit | Dependency and ABI report |
| G7 — Maintainability | Integration rebuilds from pinned upstream revisions | Reproduction instructions and patch size |

A target is not deeply integrated merely because it emits LLVM IR or accepts source code.

## Boundary-specific risks

### rustc / MIR
MIR contains Rust-specific typing, places, projections, drop semantics, regions, and compiler-context assumptions. Borrow checking is not equivalent to a generic ownership checker. Test external construction separately from an in-tree extension. Do not claim GFL memory safety by merely emitting MIR.

### Julia IR
Inference and specialization depend on Julia's method system, type lattice, world age, and runtime. Typed SSA IR may be version-sensitive. Separate IR transformation feasibility from runtime, GC, and JIT integration.

### GFortran / GIMPLE
GENERIC/GIMPLE structures are tied to GCC internals and compiler context. Plugin APIs do not necessarily expose all construction operations. Compare plugin, in-tree modification, and internal library approaches. Review GCC licensing before redistribution or shipping modified components.

### Flang / FIR
FIR is an MLIR dialect with Fortran-specific semantics and invariants. MLIR verification does not prove full Fortran semantic correctness. Determine required dialects, conversion passes, symbol conventions, runtime calls, and target configuration.

## Fallback policy

1. Preserve the failing experiment and error evidence.
2. Identify whether the cause is a missing API, compiler-context invariant, semantic mismatch, build complexity, or maintenance burden.
3. Test the nearest viable internal boundary.
4. If no reasonable internal boundary passes, compile that component through its existing toolchain and connect at a stable binary boundary.
5. Record fallback per boundary; do not discard successful deep integrations in other compilers.

## Final R0 decision table (evidence as of 2026-12-23)

| Target | Chosen boundary | G1 | G2 | G3 | G4 | G5 | G6 | G7 | Decision |
|---|---|---|---|---|---|---|---|---|---|
| rustc | `rustc_private` / MIR (nightly); `staticlib` C-ABI baseline | BLOCKED | BLOCKED | BLOCKED | PARTIAL | PASS (ABI) | PASS (ELF64) | BLOCKED | PARTIAL |
| Julia | `Compiler.IRCode` (source-mapped only) | BLOCKED | BLOCKED | BLOCKED | BLOCKED | BLOCKED | BLOCKED | BLOCKED | BLOCKED |
| GFortran | GENERIC/GIMPLE / GCC plugin (source-mapped only) | BLOCKED | BLOCKED | BLOCKED | BLOCKED | BLOCKED | BLOCKED | BLOCKED | BLOCKED |
| Flang | MLIR/FIR via `-fc1 -x mlir` (`FrontendActions.cpp:223`) | PASS | PASS | PASS | PASS | PASS | PARTIAL | BLOCKED | PARTIAL |

`PASS` entries reflect executed reproducible runs recorded in [experiment-log.md](experiment-log.md) and PRs #2–#7. `BLOCKED` indicates missing toolchain/components (`julia`, `gfortran`, nightly `rustc-dev`) or unexecuted source-from-scratch rebuilds (`G7`). No target has achieved full G1–G7 deep-integration sign-off yet.
