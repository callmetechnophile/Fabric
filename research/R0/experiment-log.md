# R0 Experiment Evidence Log

Append-only record of executed R0 experiments and current work-package statuses. Detailed artifacts are maintained on their corresponding phase PR branches (`research/roadmap/r0-*.md` and `research/evidence/r0-*/`) to avoid cross-PR merge conflicts.

## Recorded runs (2026-12-23)

~~~text
Date/time (UTC): 2026-12-23T14:25:58Z
Experiment ID: R0.1-PIN
Target/compiler: rustc, julia, gcc/gfortran, llvm/flang
Source commits:
  rust-lang/rust (main):      f516a2cf64d7968acca0ca006efd395506af700e
  JuliaLang/julia (master):   cd59d46d14f8cb4b9badba9d258bb8d1b212db2f
  gcc.gnu.org/gcc (master):   74a0d3448b53d1b04d9b54ba88914dc107c43ca4
  llvm/llvm-project (main):   a60aa0d81a4e8a6c5985da69334dd0ae30bf6fa6
Command: git ls-remote <repo> HEAD refs/heads/<branch>
Exit status: 0
Observed result: All four upstream HEAD commits pinned; source-from-scratch builds deferred/BLOCKED on this host.
Status: PARTIAL
~~~

~~~text
Date/time (UTC): 2026-12-23T14:28:00Z
Experiment ID: E01-E08 (rustc 1.100.1, x86_64-unknown-linux-gnu, WSL2 Debian 13)
Command: rustc --edition 2021 -O --emit=mir,llvm-ir,asm,link -o <out> <src>
Exit status: 0 (E01-E08 + e07_alias_ok); 1 (e07_alias_err as expected)
Observed result:
  E01=28, E02=11,42,7, E03=787200.0 (vector.body confirmed), E04=102,
  E05=80.0, E06_trace=34.0,c[0]=1.0,c[15]=16.0, E07=[11, 21, 31, 41],
  E07_err=error[E0499], E08_i64=32,E08_f64=32.0
Status: PASS
~~~

~~~text
Date/time (UTC): 2026-12-23T14:28:00Z
Experiment ID: E01, E03, E06 (gcc 14.2.0 C reference, WSL2 Debian 13)
Command: gcc -O2 -fdump-tree-optimized=<gimple> -fopt-info-vec-optimized=<vec> -o <out> <src>
Exit status: 0
Observed result: E01=28, E03=787200.0 (16-byte vector loop), E06_trace=34.0,c[0]=1.0,c[15]=16.0
Status: PASS (C reference only; gfortran itself BLOCKED - not installed)
~~~

~~~text
Date/time (UTC): 2026-12-23T14:28:20Z
Experiment ID: E01, E02, E03, E05, E06 (flang 23.1.6, Windows host)
Command: flang -fc1 -emit-hlfir / -emit-fir / -O2 -S -emit-llvm / -O2 -S
Exit status: 0 (e01_nomod, e02_branch, e03_loop, e05_array2d, e06_matmul); 1 (e01_scalar with iso_c_binding.mod missing)
Observed result: HLFIR, FIR, LLVM IR, and assembly emitted cleanly for Fortran sources without external .mod dependencies.
Status: PARTIAL
~~~

~~~text
Date/time (UTC): 2026-12-23T14:29:28Z / 14:30:58Z
Experiment ID: R0.3-PATHS
Target/compiler: All four pinned upstream repositories
Observed result: 33/33 key subsystem source files verified with byte size and blob SHA; key symbols and line numbers extracted for rustc, Julia, GCC, and Flang.
Status: PASS
~~~

~~~text
Date/time (UTC): 2026-12-23T14:29:00Z
Experiment ID: I01 (rustc 1.100.1 stable)
Observed result:
  extern crate rustc_driver -> E0463 (missing rustc-dev component)
  #![feature(custom_mir, core_intrinsics)] -> E0554 (unstable feature disallowed on stable)
Status: BLOCKED (requires nightly toolchain + rustc-dev component)
~~~

~~~text
Date/time (UTC): 2026-12-23T14:29:00Z
Experiment ID: I04 (flang 23.1.6 FIR ingestion -> ELF64 Linux execution)
Command: flang -fc1 -triple x86_64-unknown-linux-gnu -x mlir -emit-obj -O2 i04_fir_dialect.mlir -o i04_fir_linux.o
Exit status: 0 (544-byte ELF64 REL x86-64); bad FIR negative test rejected with rc=1
Observed result: Linked into x86-64 Linux ELF64 PIE executable alongside Rust staticlib and C driver -> FLANG_FIR=28 RUST=28 MATCH=YES (rc=0)
Status: PARTIAL (G1-G5 verified; G6 runtime deps and G7 source rebuild remain open)
~~~

~~~text
Date/time (UTC): 2026-12-23T14:29:00Z
Experiment ID: I05 (Rust staticlib <-> C <-> Flang-FIR ELF64 System V AMD64 ABI)
Exit status: 0
Observed result:
  I05_SCALAR=28, I05_TRACE_RM_BEFORE=34.0, I05_SCALE_RC=0, I05_TRACE_RM_AFTER=68.0,
  I05_TRACE_CM=34.0, I05_STRUCT_SIZE=40 ALIGN=8, FLANG_FIR=28 RUST=28 MATCH=YES
Status: PARTIAL (Rust+C+Flang-FIR verified; Julia and GFortran legs BLOCKED)
~~~

## Current status

| Work package | Status | Evidence PR |
|---|---|---|
| R0.1 Source acquisition/builds | PARTIAL (SHAs pinned; source rebuilds deferred) | PR #2 |
| R0.2 Baseline pipeline reproduction | PARTIAL (rustc PASS, Flang PARTIAL, C/GCC PASS; Julia/GFortran BLOCKED) | PR #3 |
| R0.3 Source archaeology | PASS (33/33 paths + key symbols verified at pinned SHAs) | PR #4 |
| R0.4 Internal integration probes | PARTIAL (I04 G1–G5 PASS, I01 stable BLOCKED, I02/I03 BLOCKED) | PR #5 |
| R0.5 Cross-engine ABI probe | PARTIAL (Rust+C+Flang-FIR ELF64 PASS; Julia/GFortran BLOCKED) | PR #6 |
| R0.6 Decision report | PARTIAL (evidence-backed interim gate published) | PR #7 |
