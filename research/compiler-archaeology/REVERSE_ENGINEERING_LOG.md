# Compiler Reverse-Engineering Log

## Host baseline

- OS: Debian GNU/Linux 13 (Trixie) under WSL2
- WSL version: record output of `wsl.exe --version` from Windows
- Kernel: record `uname -a`
- Architecture: record `uname -m`
- Git: record `git --version`
- Date acquired:
- Source root: keep under Linux filesystem, e.g. `~/src/FABRIC/sources`

## Upstream revisions

| Compiler | Repository | Commit SHA | Checkout date | Notes |
|---|---|---|---|---|
| Rust | https://github.com/rust-lang/rust | Pending | Pending | |
| Julia | https://github.com/JuliaLang/julia | Pending | Pending | |
| GCC / gfortran | https://gcc.gnu.org/git/gcc.git | Pending | Pending | |

## Environment validation

- [ ] Debian release confirmed as 13/Trixie
- [ ] Running under WSL2
- [ ] Git installed
- [ ] Build prerequisites installed
- [ ] Source root is on Linux filesystem, not `/mnt/c`
- [ ] Source checkouts completed
- [ ] Upstream revisions recorded
- [ ] Compiler binaries/version outputs recorded
- [ ] Build configurations recorded before attempting full builds

## Rust (`rustc`)

- [ ] Driver and session
- [ ] Lexer/parser/AST
- [ ] Macro expansion and name resolution
- [ ] HIR/THIR lowering
- [ ] Type inference and trait selection
- [ ] MIR construction
- [ ] Borrow checking and dataflow
- [ ] MIR optimization and const evaluation
- [ ] Monomorphization and codegen units
- [ ] LLVM interface and linking
- [ ] Query system, incremental compilation and diagnostics
- [ ] Tests and observable IR/dumps

## Julia

- [ ] Runtime startup and compiler entry
- [ ] Parser and syntax AST
- [ ] Macro expansion
- [ ] Active lowering implementation and lowered IR
- [ ] Method lookup and specialization
- [ ] Type inference
- [ ] Julia SSA representation and optimization
- [ ] LLVM lowering and custom passes
- [ ] JIT/ORC path
- [ ] AOT/object emission path
- [ ] GC/runtime integration
- [ ] Tests and IR inspection tools

## GNU Fortran / GCC

- [ ] Driver and options
- [ ] Scanner/parser
- [ ] Symbol, type, kind, rank and interface resolution
- [ ] Fortran front-end translation
- [ ] GENERIC and gimplification
- [ ] GIMPLE/Tree-SSA passes
- [ ] IPA
- [ ] RTL expansion and optimization
- [ ] Register allocation
- [ ] Target backend and assembly/object emission
- [ ] `libgfortran` runtime boundary
- [ ] Tests and dump options

## Evidence record template

### [Compiler] / [Subsystem]

- Status: [OPEN] / [DOC] / [SRC] / [RUN] / [N/A]
- Upstream commit:
- Source path:
- Line range:
- Entry point / pass registration:
- Caller chain:
- Input representation:
- Input invariants:
- Transformation:
- Output representation:
- Output invariants:
- Dependencies / state:
- Reproduction command:
- Observed output / artifact:
- FABRIC decision: adopt / adapt / reject / defer
- Open questions:
