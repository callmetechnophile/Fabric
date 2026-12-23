# R0.5 Cross-Engine ABI & Binary Interoperability Evidence (I05)

Executed `2026-12-23` on WSL2 `Debian GNU/Linux 13 (trixie)`, `x86_64` (System V AMD64 ABI, ELF64).

## 1. ABI Contract (`GflTensor2D`)

```c
typedef struct {
    double *data;         /* caller-owned buffer, non-null for valid ops */
    size_t rows;
    size_t cols;
    ptrdiff_t row_stride; /* elements per row step (col-major: 1, row-major: cols) */
    ptrdiff_t col_stride; /* elements per col step (col-major: rows, row-major: 1) */
} GflTensor2D;
```
- Verified layout: `sizeof(GflTensor2D) = 40`, `_Alignof(GflTensor2D) = 8`.
- Ownership: caller allocates, initializes, and frees `data`; callee borrows mutably only for the duration of the call and returns integer status codes (`0` = OK, `-1` = null descriptor, `-2` = null buffer).
- No unwinding crosses the `extern "C"` boundary in this probe (panic-safety contract must be finalized in R5).

## 2. Rust `staticlib` ↔ C (`gcc 14.2.0`)

Commands:
```bash
rustc --edition 2021 --crate-type=staticlib -O gfl_abi.rs -o libgfl_abi.a
gcc -O2 -Wall -Wextra -std=c11 driver.c libgfl_abi.a -lpthread -ldl -lm -o i05_abi_test
./i05_abi_test
```

Output (`I05_BUILD_RC=0`, `I05_RUN_RC=0`):
```text
I05_SCALAR=28 (expect 28)
I05_TRACE_RM_BEFORE=34.0 (expect 34.0)
I05_SCALE_RC=0
I05_TRACE_RM_AFTER=68.0 (expect 68.0)
I05_TRACE_CM=34.0 (expect 34.0)
I05_STRUCT_SIZE=40 ALIGN=8
```

## 3. 3-Way ELF64 Link: C + Rust + Flang FIR (`i04_fir_linux.o`)

Command:
```bash
gcc -O2 -Wall -Wextra combined.c libgfl_abi.a i04_fir_linux.o -lpthread -ldl -lm -o i04_i05_bin
./i04_i05_bin
```

Output (`COMBINED_RC=0`):
```text
FLANG_FIR=28 RUST=28 MATCH=YES
```

## 4. ELF64 inspection (`readelf -h`, `nm -g`, `ldd`)

```text
Class:                             ELF64
Data:                              2's complement, little endian
OS/ABI:                            UNIX - System V
Type:                              DYN (Position-Independent Executable file)
Machine:                           Advanced Micro Devices X86-64
```

Exported `gfl_` symbols:
```text
00000000000b6c70 T gfl_fir_probe
00000000000161d0 T gfl_rust_mat_trace
00000000000162b0 T gfl_rust_scalar
00000000000162c0 T gfl_rust_scale_inplace
```

Shared library dependencies (`i05_abi_test`):
```text
linux-vdso.so.1
libgcc_s.so.1 => /lib/x86_64-linux-gnu/libgcc_s.so.1
libc.so.6 => /lib/x86_64-linux-gnu/libc.so.6
/lib64/ld-linux-x86-64.so.2
```

## 5. Blocked legs

- **Julia**: `julia` not installed (no Debian 13 apt candidate).
- **GFortran**: `gfortran` not installed (Debian 13 apt candidate `4:14.2.0-1`).
- **Flang runtime descriptors (`!fir.box`)**: Not yet tested across the C/Rust boundary; only scalar `!fir.ref<i64>` FIR calls were linked.
