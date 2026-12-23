# FABRIC Compiler Archaeology

**Status:** R0 research workspace  
**Host:** Debian 13 (Trixie) on WSL2  
**Targets:** Rust `rustc`, Julia compiler, GNU Fortran (`gfortran`)

This workspace records a source-backed investigation of three compiler implementations relevant to FABRIC. It is research documentation, not an implementation of FABRIC's compiler.

## Scope and boundaries

| Target | Compiler under study | Source repository | Explicitly out of scope |
|---|---|---|---|
| Rust | `rustc` | https://github.com/rust-lang/rust | Cargo internals except where build orchestration affects compiler experiments |
| Julia | Julia compiler and runtime boundary | https://github.com/JuliaLang/julia | Pkg internals except where required to build/test Julia |
| Fortran | GNU Fortran front end and GCC middle/back end | https://gcc.gnu.org/git/gcc.git | Other GCC language front ends unless shared infrastructure requires context |

Python is not a fourth compiler target in this study. It may be used for analysis scripts and experiment orchestration.

## Debian 13 / WSL setup

Run from the Debian 13 WSL distribution, not Windows PowerShell:

```bash
sudo apt update
bash scripts/setup_debian13_wsl.sh
```

Keep source trees and build directories inside the Linux filesystem (for example, `~/src/FABRIC`), not under `/mnt/c`. This avoids WSL/DrvFS metadata and small-file performance penalties during large compiler checkouts and builds.

## Acquire source

```bash
mkdir -p ~/src
cd ~/src
git clone https://github.com/callmetechnophile/Fabric.git
cd Fabric
bash scripts/download_compiler_sources.sh
```

The source acquisition script uses shallow, blob-filtered clones and sparse checkout. It does not claim that the compilers are built. It records exact upstream commit IDs in `research/compiler-archaeology/SOURCE_REVISIONS.md`.

To refresh an existing checkout deliberately:

```bash
git -C sources/rust fetch --depth 1 origin
git -C sources/rust checkout FETCH_HEAD
```

Repeat for Julia and GCC only when intentionally moving the research baseline. Record the resulting commit IDs and date.

## Evidence marking

Every subsystem must carry one of these states:

- `[OPEN]` — not yet inspected.
- `[DOC]` — responsibility supported by official documentation.
- `[SRC]` — implementation traced in source, including entry point and caller/callee.
- `[RUN]` — behavior reproduced with a controlled experiment and captured output.
- `[N/A]` — no distinct subsystem exists in this compiler, with explanation.

Do not promote a stage to `[SRC]` based only on a directory name or symbol search. Do not promote it to `[RUN]` without a reproducible command and captured artifact.

## Investigation sequence

1. Pin upstream revisions and record host/toolchain versions.
2. Locate compiler driver and compilation-session entry points.
3. Trace source text through lexer, parser and AST.
4. Trace name resolution, macro/preprocessor processing and semantic analysis.
5. Follow every IR lowering boundary and record invariants.
6. Trace pass scheduling, optimization and generic specialization.
7. Follow target lowering, register allocation, assembly/object emission and linking.
8. Separate compiler, runtime, standard library, package manager and build system.
9. Run controlled examples and capture IR/dumps/diagnostics.
10. Compare findings against FABRIC's proposed typed SSA IR and backend boundaries.

## Non-goals for this phase

- Reimplementing any upstream compiler.
- Copying large upstream codebases into FABRIC.
- Claiming feature parity or production readiness.
- Building all three compilers before the source maps are complete.
- Designing FABRIC language syntax based only on the upstream compiler internals.

## Documents

- [COMPILER_SUBSYSTEM_INVENTORY.md](../../research/compiler-archaeology/COMPILER_SUBSYSTEM_INVENTORY.md) — comparative subsystem map and source questions.
- [REVERSE_ENGINEERING_LOG.md](../../research/compiler-archaeology/REVERSE_ENGINEERING_LOG.md) — per-stage evidence record.
- [SOURCE_ACQUISITION_STATUS.md](../../research/compiler-archaeology/SOURCE_ACQUISITION_STATUS.md) — checkout/build status and revision tracking.

Shell scripts under `scripts/` are enforced as LF via `.gitattributes`, and the default checkout directory `/sources/` is ignored via `.gitignore`.
