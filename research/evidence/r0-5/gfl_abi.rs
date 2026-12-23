#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct GflTensor2D {
    pub data: *mut f64,
    pub rows: usize,
    pub cols: usize,
    pub row_stride: isize,
    pub col_stride: isize,
}

#[no_mangle]
pub extern "C" fn gfl_rust_scalar(a: i64, b: i64) -> i64 {
    (a + b) * 3 - (a ^ b)
}

#[no_mangle]
pub extern "C" fn gfl_rust_mat_trace(t: *const GflTensor2D) -> f64 {
    assert!(!t.is_null());
    let desc = unsafe { &*t };
    let n = desc.rows.min(desc.cols);
    let mut trace = 0.0f64;
    for i in 0..n {
        let offset = (i as isize) * desc.row_stride + (i as isize) * desc.col_stride;
        trace += unsafe { *desc.data.offset(offset) };
    }
    trace
}

#[no_mangle]
pub extern "C" fn gfl_rust_scale_inplace(t: *mut GflTensor2D, alpha: f64) -> i32 {
    if t.is_null() {
        return -1;
    }
    let desc = unsafe { &mut *t };
    if desc.data.is_null() {
        return -2;
    }
    for r in 0..desc.rows {
        for c in 0..desc.cols {
            let offset = (r as isize) * desc.row_stride + (c as isize) * desc.col_stride;
            unsafe {
                let p = desc.data.offset(offset);
                *p *= alpha;
            }
        }
    }
    0
}
