# R0 Controlled Experiment Matrix

## Shared test cases

| ID | Workload | Required observation | Main question |
|---|---|---|---|
| E01 | Scalar arithmetic | IR, assembly, result | Basic lowering and constant folding |
| E02 | Conditional branches | CFG/SSA form, result | Control-flow representation |
| E03 | Counted loop and reduction | Loop IR, vectorization report, result | Loop optimization and vectorization |
| E04 | Function call | Call IR, symbol and ABI details | Function lowering and calling convention |
| E05 | 2-D array operation | Shape/layout handling, result | Array semantics and memory layout |
| E06 | Matrix multiplication | Kernel path, numerical result | Numerical lowering and optimization |
| E07 | Aliased and non-aliased memory | Diagnostics and optimized IR | Alias assumptions and safety |
| E08 | Generic/specialized function | Inference/specialization output | Type specialization behaviour |

Not every experiment has equivalent semantics in every language. Document differences instead of forcing misleading equivalence.

## Per-target evidence

### rustc
Capture MIR before/after relevant transformations, borrow-checking/dataflow diagnostics for E07, LLVM IR and native assembly where available, flags and target triple.

### Julia
Capture lowered and typed IR, SSA optimization observations, LLVM IR and native assembly. Report warm-up and steady-state timings separately.

### GFortran
Capture frontend diagnostics, available GENERIC/GIMPLE dumps, optimization/vectorization reports, RTL/assembly where useful, GCC revision and build options.

### Flang
Capture parse/semantic diagnostics, HLFIR/FIR dumps, MLIR pass output, LLVM IR and native assembly, LLVM revision and build options.

## Integration probes

| ID | Target | Minimal probe | Pass evidence |
|---|---|---|---|
| I01 | rustc | Construct/introduce a minimal valid MIR function through a viable internal entry point | MIR validation, selected pass, native output, correct execution |
| I02 | Julia | Construct or transform a minimal typed function within the compiler environment | Inference/verification, optimization, native output, correct execution |
| I03 | GFortran | Construct/import a minimal GCC representation within a compatible GCC context | GIMPLE validation, selected pass, native output, correct execution |
| I04 | Flang | Construct a minimal FIR module and run an MLIR/FIR pipeline | MLIR verification, selected pass, LLVM lowering, correct execution |
| I05 | ABI | Call exported functions across required language boundaries | Correct result, documented ownership, no ABI violations |

If a representation cannot be constructed externally, record the blocking invariant or missing interface and test the nearest viable internal boundary. Do not call an API unsupported without testing in-tree or plugin options.

## Results template

Record experiment ID/date, target, source revision, build configuration, host, exact command and input, exit status, logs/artifacts, expected and observed result, numerical tolerance, status, explanation, and next action.

## Benchmark rules

- Report compile time, first-call/JIT time, and steady-state runtime separately.
- Run repeated trials and report median and dispersion.
- Use identical input sizes and thread limits where possible.
- Do not compare debug builds with optimized builds.
- Record external BLAS/runtime dependencies.
- Correctness is a gate; performance is evaluated only after correctness passes.
