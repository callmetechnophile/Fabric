#include <stdint.h>
#include <stdio.h>

extern int64_t gfl_fir_probe(const int64_t *a, const int64_t *b);
extern int64_t gfl_rust_scalar(int64_t a, int64_t b);

int main(void) {
    int64_t a = 10, b = 4;
    int64_t r_fir = gfl_fir_probe(&a, &b);
    int64_t r_rust = gfl_rust_scalar(a, b);
    printf("FLANG_FIR=%ld RUST=%ld MATCH=%s\n",
           (long)r_fir, (long)r_rust, (r_fir == 28 && r_rust == 28 && r_fir == r_rust) ? "YES" : "NO");
    return (r_fir == 28 && r_rust == 28) ? 0 : 1;
}
