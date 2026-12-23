# R0.2 Baseline Experiment Results (2026-12-23)

## 1. rustc 1.100.1 — WSL2 Debian 13 (`x86_64-unknown-linux-gnu`)

Command template:
```bash
rustc --edition 2021 -O --emit=mir,llvm-ir,asm,link -o out/rust/<name> rust/<name>.rs
```

| Workload | Compile (ms) | MIR lines | LLVM IR lines | ASM lines | Execution output | Status |
|---|---|---|---|---|---|---|
| `e01_scalar` | 3522 | 113 | 146 | 156 | `E01=28` | PASS |
| `e02_branch` | 3465 | 226 | 174 | 170 | `E02=11,42,7` | PASS |
| `e03_loop` | 3882 | 412 | 382 | 398 | `E03=787200.0` | PASS (`vector.body` in LLVM IR) |
| `e04_call` | 3474 | 142 | 160 | 203 | `E04=102` | PASS |
| `e05_array2d` | 3739 | 318 | 228 | 248 | `E05=80.0` | PASS |
| `e06_matmul` | 3938 | 930 | 569 | 607 | `E06_trace=34.0,c[0]=1.0,c[15]=16.0` | PASS |
| `e07_alias_ok` | 3794 | 322 | 322 | 290 | `E07=[11, 21, 31, 41]` | PASS |
| `e07_alias_err` | — | — | — | — | exit 1: `error[E0499]` | PASS (expected borrowck rejection) |
| `e08_generic` | 3580 | 444 | 146 | 147 | `E08_i64=32,E08_f64=32.0` | PASS |

Notes:
- Single-trial wall-clock compile times include cold process startup and emitting all four artifact formats (`mir,llvm-ir,asm,link`). Multi-trial steady-state runtime benchmarks remain pending.
- `e03_loop` confirmed loop vectorization (`vector.body` with `<2 x i32>` induction vector in LLVM IR).

## 2. C reference — gcc 14.2.0 — WSL2 Debian 13 (`x86_64-linux-gnu`)

Command template:
```bash
gcc -O2 -fdump-tree-optimized=out/c/<name>.gimple -fopt-info-vec-optimized=out/c/<name>.vec -o out/c/<name> c/<name>.c
```

| Workload | Compile (ms) | GIMPLE lines | Execution output | Notes | Status |
|---|---|---|---|---|---|
| `e01_scalar` | 788 | 32 | `E01=28` | Matches Rust `E01=28`; `main` constant-folded to `printf("E01=%ld\n", 28)` | PASS |
| `e03_loop` | 693 | 108 | `E03=787200.0` | `optimized: loop vectorized using 16 byte vectors` | PASS |
| `e06_matmul` | 694 | 165 | `E06_trace=34.0,c[0]=1.0,c[15]=16.0` | Matches Rust output | PASS |

## 3. Flang 23.1.6 — Windows host (`x86_64-pc-windows-msvc`)

Commands:
```powershell
flang -fc1 -emit-hlfir <src> -o <out>.hlfir
flang -fc1 -emit-fir   <src> -o <out>.fir
flang -O2 -S -emit-llvm <src> -o <out>.ll
flang -O2 -S           <src> -o <out>.s
```

| Workload | HLFIR rc (lines) | FIR rc (lines) | LLVM IR rc (lines) | ASM rc (lines) | Total dump ms | Status |
|---|---|---|---|---|---|---|
| `e01_scalar` (`iso_c_binding`) | 1 (err) | 1 (err) | 0 (71) | 0 (121) | 1777 | PARTIAL (`-fc1` missing `iso_c_binding.mod`) |
| `e01_nomod` (no module) | 0 (26) | 0 (26) | — | — | — | PASS (IR emit) |
| `e02_branch` | 0 (38) | 0 (36) | 0 (39) | 0 (32) | 1320 | PASS (IR/asm emit) |
| `e03_loop` | 0 (47) | 0 (48) | 0 (103) | 0 (82) | 1395 | PASS (IR/asm emit; `fmul contract double` unrolled) |
| `e05_array2d` | — | 0 (84) | — | — | — | PASS (FIR emit) |
| `e06_matmul` | 0 (54) | 0 (97) | 0 (138) | 0 (144) | 1303 | PASS (IR/asm emit; uses `!fir.box` + `fir.embox`) |

Notes:
- Standalone Windows linking/execution of Fortran executables is not verified in this environment because `clang` lacks MSVC SDK headers (`stdio.h` not found).
- Cross-target ELF64 lowering and Linux execution of a hand-authored FIR module IS verified in R0.4 (`I04`) and R0.5 (`I05`).

## 4. Blocked targets

- **Julia**: `julia` not installed on Windows or WSL2 Debian 13 (no Debian 13 apt candidate).
- **GFortran**: `gfortran` not installed on Windows or WSL2 Debian 13 (Debian 13 apt candidate `4:14.2.0-1`).
