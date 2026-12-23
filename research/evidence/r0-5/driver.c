#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <math.h>

typedef struct {
    double *data;
    size_t rows;
    size_t cols;
    ptrdiff_t row_stride;
    ptrdiff_t col_stride;
} GflTensor2D;

extern int64_t gfl_rust_scalar(int64_t a, int64_t b);
extern double gfl_rust_mat_trace(const GflTensor2D *t);
extern int32_t gfl_rust_scale_inplace(GflTensor2D *t, double alpha);

int main(void) {
    int64_t s = gfl_rust_scalar(10, 4);
    double row_major[16];
    for (int i = 0; i < 16; ++i) row_major[i] = (double)(i + 1);
    GflTensor2D t_rm = { row_major, 4, 4, 4, 1 };
    double tr_before = gfl_rust_mat_trace(&t_rm);
    int32_t rc = gfl_rust_scale_inplace(&t_rm, 2.0);
    double tr_after = gfl_rust_mat_trace(&t_rm);

    double col_major[16];
    for (int r = 0; r < 4; ++r)
        for (int c = 0; c < 4; ++c)
            col_major[c * 4 + r] = (double)(r * 4 + c + 1);
    GflTensor2D t_cm = { col_major, 4, 4, 1, 4 };
    double tr_cm = gfl_rust_mat_trace(&t_cm);

    printf("I05_SCALAR=%ld (expect 28)\n", (long)s);
    printf("I05_TRACE_RM_BEFORE=%.1f (expect 34.0)\n", tr_before);
    printf("I05_SCALE_RC=%d\n", rc);
    printf("I05_TRACE_RM_AFTER=%.1f (expect 68.0)\n", tr_after);
    printf("I05_TRACE_CM=%.1f (expect 34.0)\n", tr_cm);
    printf("I05_STRUCT_SIZE=%zu ALIGN=%zu\n", sizeof(GflTensor2D), _Alignof(GflTensor2D));

    int ok = (s == 28) && (fabs(tr_before - 34.0) < 1e-12) && (rc == 0)
        && (fabs(tr_after - 68.0) < 1e-12) && (fabs(tr_cm - 34.0) < 1e-12);
    return ok ? 0 : 1;
}
