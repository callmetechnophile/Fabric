# R0.6 Interim Feasibility Decision Report (2026-12-23)

## Executive summary

Based on executed evidence from R0.1–R0.5 (PRs #1–#6):

1. **Flang / FIR is the strongest validated Strategy B target so far.** Raw hand-authored MLIR/FIR modules using `!fir.ref<i64>` and `fir.load` are accepted directly by `flang -fc1 -x mlir`, verified by MLIR (invalid return types rejected with `rc=1`), lowered with Flang TBAA metadata, cross-emitted as `x86_64-unknown-linux-gnu` `ELF64` object files (`544` bytes), and linked/executed cleanly alongside C and Rust (`FLANG_FIR=28 RUST=28 MATCH=YES`, `rc=0`).
2. **rustc / MIR requires nightly + `rustc-dev` (or an in-tree backend).** On stable `rustc 1.100.1`, `extern crate rustc_driver` fails with `E0463` and `#![feature(custom_mir, core_intrinsics)]` fails with `E0554`. However, Rust `staticlib` C-ABI interop over `GflTensor2D` (`#[repr(C)]`, 40 bytes, align 8, row-major & column-major strides) **passes** cleanly on Linux `ELF64`.
3. **Julia (`IRCode`) and GFortran (`GIMPLE`) are `BLOCKED` on this host** because neither compiler binary is installed (both have verified pinned upstream commit SHAs and source maps in R0.3).
4. **R1 (Unified GFL frontend & semantic foundation)** can proceed independently of blocked backend probes, while **R2–R4** deep backend integration remains gated on resolving the remaining `BLOCKED` probes below.

## Per-target recommendation

| Target | Recommended next boundary | Strategy | Evidence & rationale |
|---|---|---|---|
| **Flang** | Direct MLIR/FIR emission fed to `flang -fc1 -x mlir` (`FrontendActions.cpp:223`) | **Strategy B (deep internal)** | Passes G1–G5 today. Next: test `!fir.box` array descriptors and Fortran runtime calls (`G6`), and rebuild from pinned SHA `a60aa0d81a4e` (`G7`). |
| **rustc** | Re-test `rustc_private` MIR on pinned nightly; retain `extern "C"` / `staticlib` boundary as Strategy A fallback | **Strategy B pending I01 / Strategy A fallback proven** | `E01`–`E08` baseline + `I05` ABI `PASS`. Because `Body<'tcx>` is tied to `TyCtxt<'tcx>` lifetimes without a stable external API, `rustc` carries higher upstream maintenance cost than Flang FIR. |
| **Julia** | Keep `BLOCKED` until Julia toolchain is installed in Linux env; then probe `Compiler.IRCode` + `verify_ir` | **Pending evidence** | Source map verified at `cd59d46d14f8` (`Compiler/src/ssair/ir.jl`, `verify.jl`). |
| **GFortran** | Keep `BLOCKED` until `gfortran` (`apt: 4:14.2.0-1`) is installed; compare GCC plugin vs Strategy A Fortran source/ABI boundary | **Pending evidence (licensing review required)** | Source map verified at `74a0d3448b53` (`gcc/plugin.h`, `gcc/passes.cc`). GPL compatibility must be reviewed before shipping modified GCC internals. |

## Required actions to close R0 completely

1. Install `nightly` Rust with `rust-src`, `rustc-dev`, and `llvm-tools-preview` (under isolated storage per policy) and re-run **I01**.
2. Install `gfortran` and `julia` in the Linux x86-64 environment and execute **E01–E08**, **I02**, **I03**, and **I05** legs.
3. Run multi-trial steady-state performance benchmarks (median + dispersion) for **E01–E08**.
4. Test Flang `!fir.box` array descriptors and runtime library linkage (`G6`).
5. Execute reproducible source-from-scratch builds from the pinned SHAs (`G7`).

## Evidence references

- PR #1: `research/R0/source-manifest.yaml`, `experiment-log.md`, `integration-feasibility.md`
- PR #2: `research/roadmap/r0-1.md` (pinned SHAs & host inventory)
- PR #3: `research/evidence/r0-2/` (E01–E08 results & IR excerpts)
- PR #4: `research/evidence/r0-3/subsystem-maps.md` (33/33 verified upstream files & symbols)
- PR #5: `research/evidence/r0-4/probes.md` (`I04` Flang FIR probe & `I01` blockers)
- PR #6: `research/evidence/r0-5/report.md` (3-way C+Rust+Flang-FIR ELF64 ABI proof)
