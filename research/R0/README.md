# GFL Versho R0 — Compiler Archaeology

**Status:** Interim R0 evidence recorded (2026-12-23); full source-from-scratch builds and Julia/GFortran targets remain `BLOCKED`.  
**Primary strategy:** B — internal compiler integration.  
**Fallback:** A — compiler orchestration, only at boundaries that fail feasibility gates.

## Configuration

| Parameter | Selection |
|---|---|
| Rust | rustc |
| Julia | Julia compiler |
| Fortran | Both GFortran and Flang |
| Integration depth | Internal compiler architecture and IR |
| Source policy | Latest upstream at acquisition time; every run records immutable revisions |

## Objective

Determine, with source-level evidence and reproducible experiments, whether GFL can integrate deeply with selected compiler internals. Identify representations, invariants, pass interfaces, code-generation paths, and maintenance costs.

This phase does not rewrite the four compilers and does not assume their IRs are interchangeable.

## Research documents

- [Research plan](plan.md)
- [Experiment matrix](experiment-matrix.md)
- [Integration feasibility gates](integration-feasibility.md)
- [Source manifest template](source-manifest.yaml)
- [Evidence log](experiment-log.md)

## R0 exit criteria

1. All four compiler source trees and build environments are identified and revision-pinned.
2. Baseline experiments compile and run for each compiler where supported.
3. Relevant pipelines are mapped to source files, data structures, and pass entry points.
4. IR dumps and native outputs are retained for controlled experiments.
5. Internal integration prototypes are attempted independently for all four targets.
6. Every target receives a documented pass/fail/partial/blocked assessment.
7. A recommendation is made per boundary: deep integration, alternative internal boundary, or fallback orchestration.

## Evidence discipline

A source path or documentation page is a lead, not proof. Record the exact revision, symbol/function, call path, experiment command, output artifact, and observed result. Mark unverified assumptions explicitly. Do not claim an integration works until a reproducible prototype demonstrates it.
