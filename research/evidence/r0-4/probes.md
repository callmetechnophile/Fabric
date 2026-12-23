# R0.4 Internal Integration Probe Evidence (2026-12-23)

## I04 — Flang 23.1.6 MLIR/FIR ingestion (`PASS` G1–G5)

Input module: [`i04_fir_dialect.mlir`](i04_fir_dialect.mlir)  
Negative verifier input: [`i04_bad.mlir`](i04_bad.mlir)

### G1 / G3 / G4 — Positive lowering to LLVM IR & ELF64 object
```powershell
flang -fc1 -x mlir -emit-llvm -O2 i04_fir_dialect.mlir -o out/i04_fir_dialect.ll
# rc=0 (emits Flang TBAA metadata: "Flang function root gfl_fir_probe")

flang -fc1 -x mlir -emit-obj -O2 i04_fir_dialect.mlir -o out/i04_fir_dialect.obj
# rc=0, 359 bytes (Windows COFF x86-64)

flang -fc1 -triple x86_64-unknown-linux-gnu -x mlir -emit-obj -O2 i04_fir_dialect.mlir -o out/i04_fir_linux.o
# rc=0, 544 bytes (ELF64 REL x86-64, UNIX - System V, symbol T gfl_fir_probe)
```

Excerpt from generated LLVM IR (`out/i04_fir_dialect.ll`):
```llvm
define i64 @gfl_fir_probe(ptr noalias nofree readonly captures(none) %0, ptr noalias nofree readonly captures(none) %1) local_unnamed_addr #0 {
  %3 = load i64, ptr %0, align 8, !tbaa !1
  %4 = load i64, ptr %1, align 8, !tbaa !7
  %5 = add i64 %4, %3
  %6 = mul i64 %5, 3
  %7 = xor i64 %4, %3
  %8 = sub i64 %6, %7
  ret i64 %8
}
!6 = !{!"Flang function root gfl_fir_probe"}
```

### G2 — Negative verifier rejection
```powershell
flang -fc1 -x mlir -emit-llvm i04_bad.mlir -o out/i04_bad.ll
# rc=1
```
Output:
```text
error: type of return operand 0 ('i64') doesn't match function result type ('i32') in function @bad_fir
```

### G5 — Linux x86-64 ELF64 execution
Linked `i04_fir_linux.o` against C driver + Rust `staticlib` on WSL2 Debian 13 (`gcc 14.2.0`):
```text
FLANG_FIR=28 RUST=28 MATCH=YES
COMBINED_RC=0
```

### Open gaps for I04
- **G6 (partial)**: Probe uses scalar `!fir.ref<i64>` only; Fortran runtime library calls (e.g., `matmul` descriptors, I/O, allocatables) have not yet been tested via raw FIR ingestion.
- **G7 (`BLOCKED`)**: Tested against preinstalled `flang 23.1.6` (`5b10d2d7`), not yet rebuilt from pinned upstream `a60aa0d81a4e`.

---

## I01 — rustc 1.100.1 stable (`BLOCKED`)

Tested on WSL2 Debian 13 (`stable-x86_64-unknown-linux-gnu`):

1. `extern crate rustc_driver;` (`probe_private.rs`, exit `1`):
```text
error[E0463]: can't find crate for `rustc_driver`
  = help: maybe you need to install the missing components with: `rustup component add rust-src rustc-dev llvm-tools-preview`
```

2. `#![feature(custom_mir, core_intrinsics)]` (`probe_custom_mir.rs`, exit `1`):
```text
error[E0554]: `#![feature]` may not be used on the stable release channel
warning: the feature `custom_mir` is internal to the compiler or standard library
```

Note: Stable rustc rejects both `rustc_private` and `custom_mir`. Next step is installing `nightly` + `rustc-dev` (in `D:\Packages` / isolated rustup home) and re-testing MIR construction via `rustc_driver::Callbacks`.

---

## I02 (Julia) & I03 (GFortran) — `BLOCKED`

Neither `julia` nor `gfortran` is installed in the test environment. See R0.3 (`research/evidence/r0-3/subsystem-maps.md` in PR #4) for the verified internal entry points.
