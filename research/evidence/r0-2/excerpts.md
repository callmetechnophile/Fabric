# R0.2 Verbatim IR & Diagnostic Excerpts

## rustc 1.100.1 — `e01_scalar.mir`

```text
fn e01_scalar(_1: i64, _2: i64) -> i64 {
    debug a => _1;
    debug b => _2;
    let mut _0: i64;
    let mut _3: i64;
    let mut _4: i64;
    let mut _5: i64;

    bb0: {
        StorageLive(_3);
        StorageLive(_4);
        _4 = Add(copy _1, copy _2);
        _3 = Mul(move _4, const 3_i64);
        StorageDead(_4);
        StorageLive(_5);
        _5 = BitXor(copy _1, copy _2);
        _0 = Sub(move _3, move _5);
        StorageDead(_5);
        StorageDead(_3);
        return;
    }
}
```

## rustc 1.100.1 — `e03_loop.ll` (vectorization excerpt)

```llvm
  br i1 %1, label %bb3.i.i, label %vector.body
vector.body:                                      ; preds = %bb3.i, %vector.body
  %index = phi i64 [ %index.next.2, %vector.body ], [ 0, %bb3.i ]
  %vec.ind = phi <2 x i32> [ %vec.ind.next.2, %vector.body ], [ <i32 1, i32 2>, %bb3.i ]
```

## rustc 1.100.1 — `e07_alias_err` borrow-checker diagnostic

```text
error[E0499]: cannot borrow `data[_]` as mutable more than once at a time
 --> e07_alias_err.rs:4:14
  |
3 |     let r1 = &mut data[0];
  |              ------------ first mutable borrow occurs here
4 |     let r2 = &mut data[1];
  |              ^^^^^^^^^^^^ second mutable borrow occurs here
5 |     *r1 += *r2;
  |     ---------- first borrow later used here
  |
  = help: use `.split_at_mut(position)` to obtain two mutable non-overlapping sub-slices
```

## gcc 14.2.0 — `e01_scalar.gimple` (C reference)

```c
int64_t e01_scalar (int64_t a, int64_t b)
{
  long int _1;
  long int _2;
  long int _3;
  int64_t _6;

  <bb 2> [local count: 1073741824]:
  _1 = a_4(D) + b_5(D);
  _2 = _1 * 3;
  _3 = a_4(D) ^ b_5(D);
  _6 = _2 - _3;
  return _6;
}
```

`e03_loop.vec`:
```text
c/e03_loop.c:5:26: optimized: loop vectorized using 16 byte vectors
```

## flang 23.1.6 — `e01_nomod.hlfir`

```mlir
func.func @_QPe01_scalar(%arg0: i64 {fir.bindc_name = "a"}, %arg1: i64 {fir.bindc_name = "b"}) -> i64 {
  %0 = fir.dummy_scope : !fir.dscope
  %1 = fir.alloca i64
  fir.store %arg0 to %1 : !fir.ref<i64>
  %2:2 = hlfir.declare %1 dummy_scope %0 arg 1 {fortran_attrs = #fir.var_attrs<value>, uniq_name = "_QFe01_scalarEa"} : (!fir.ref<i64>, !fir.dscope) -> (!fir.ref<i64>, !fir.ref<i64>)
  %c3_i64 = arith.constant 3 : i64
  %7 = fir.load %2#0 : !fir.ref<i64>
  %8 = fir.load %4#0 : !fir.ref<i64>
  %9 = arith.addi %7, %8 : i64
  %10 = hlfir.no_reassoc %9 : i64
  %11 = arith.muli %c3_i64, %10 : i64
  %14 = arith.xori %12, %13 : i64
  %15 = arith.subi %11, %14 : i64
  hlfir.assign %15 to %6#0 : i64, !fir.ref<i64>
  %16 = fir.load %6#0 : !fir.ref<i64>
  return %16 : i64
}
```

Note: `hlfir.no_reassoc` explicitly preserves Fortran parenthesis evaluation semantics.

## flang 23.1.6 — `e06_matmul.fir` (shape & descriptor excerpt)

```mlir
func.func @_QPe06_matmul(%arg0: !fir.ref<!fir.array<?x?xf64>> {fir.bindc_name = "a"},
                         %arg1: !fir.ref<!fir.array<?x?xf64>> {fir.bindc_name = "b"},
                         %arg2: !fir.ref<!fir.array<?x?xf64>> {fir.bindc_name = "c"},
                         %arg3: i32 {fir.bindc_name = "n"}) {
  %0 = fir.alloca !fir.box<!fir.array<?x?xf64>>
  ...
  %15 = fir.shape %9, %14 : (index, index) -> !fir.shape<2>
  %16 = fir.declare %arg0(%15) dummy_scope %2 arg 1 {fortran_attrs = #fir.var_attrs<intent_in>, uniq_name = "_QFe06_matmulEa"} : (!fir.ref<!fir.array<?x?xf64>>, !fir.shape<2>, !fir.dscope) -> !fir.ref<!fir.array<?x?xf64>>
  %17 = fir.embox %16(%15) : (!fir.ref<!fir.array<?x?xf64>>, !fir.shape<2>) -> !fir.box<!fir.array<?x?xf64>>
```
