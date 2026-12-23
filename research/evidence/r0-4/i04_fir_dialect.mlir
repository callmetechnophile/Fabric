module attributes {dlti.dl_spec = #dlti.dl_spec<#dlti.dl_entry<!llvm.ptr, dense<64> : vector<4xi64>>>} {
  func.func @gfl_fir_probe(%arg0: !fir.ref<i64> {fir.bindc_name = "a"}, %arg1: !fir.ref<i64> {fir.bindc_name = "b"}) -> i64 {
    %0 = fir.load %arg0 : !fir.ref<i64>
    %1 = fir.load %arg1 : !fir.ref<i64>
    %c3 = arith.constant 3 : i64
    %sum = arith.addi %0, %1 : i64
    %prod = arith.muli %sum, %c3 : i64
    %x = arith.xori %0, %1 : i64
    %res = arith.subi %prod, %x : i64
    return %res : i64
  }
}
