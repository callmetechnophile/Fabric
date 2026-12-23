# R0.3 Verified Compiler Subsystem Maps

All file sizes, blob SHAs, symbols, and line numbers below were fetched directly from the pinned upstream commit SHAs on `2026-12-23` via the GitHub API.

---

## 1. `rust-lang/rust` @ `f516a2cf64d7968acca0ca006efd395506af700e`

| Stage | Path | Size (bytes) | Blob SHA |
|---|---|---|---|
| AST | `compiler/rustc_ast/src/ast.rs` | 156997 | `e691ad86e99e` |
| HIR | `compiler/rustc_hir/src/hir.rs` | 192243 | `51768a7e0127` |
| MIR data structures | `compiler/rustc_middle/src/mir/mod.rs` | 65505 | `cf4a596595a8` |
| THIR → MIR builder | `compiler/rustc_mir_build/src/builder/mod.rs` | 46908 | `688d98526d4f` |
| Borrow checking | `compiler/rustc_borrowck/src/lib.rs` | 115132 | `efe89fcd40a3` |
| MIR optimization passes | `compiler/rustc_mir_transform/src/lib.rs` | 36481 | `311459978217` |
| LLVM codegen backend | `compiler/rustc_codegen_llvm/src/lib.rs` | 888 | `458175977e38` |
| Compiler driver | `compiler/rustc_driver_impl/src/lib.rs` | 67393 | `9978d18661a7` |

Verified symbols:
- `compiler/rustc_middle/src/mir/mod.rs`:
  - `L209: pub struct Body<'tcx>`
  - `L1332: pub struct BasicBlockData<'tcx>`
- `compiler/rustc_driver_impl/src/lib.rs`:
  - `L120: pub trait Callbacks`

Pipeline boundary notes:
- `Body<'tcx>` is arena-allocated against Rust's query context (`TyCtxt<'tcx>`). There is no stable external MIR serialization API; integration requires `rustc_private` (nightly + `rustc-dev`) or an in-tree backend/fork.

---

## 2. `JuliaLang/julia` @ `cd59d46d14f8cb4b9badba9d258bb8d1b212db2f`

| Stage | Path | Size (bytes) | Blob SHA |
|---|---|---|---|
| Parsing / AST | `src/ast.c` | 50024 | `10b9533868a2` |
| Abstract interpretation | `Compiler/src/abstractinterpretation.jl` | 251848 | `b485d743ac7e` |
| Type inference | `Compiler/src/typeinfer.jl` | 131093 | `54a0aa2ada62` |
| Typed SSA IR | `Compiler/src/ssair/ir.jl` | 89770 | `fba3ec7cf2ee` |
| SSA passes | `Compiler/src/ssair/passes.jl` | 117637 | `dc0675605d9e` |
| IR verifier | `Compiler/src/ssair/verify.jl` | 21910 | `0cb64858e7c3` |
| LLVM codegen | `src/codegen.cpp` | 550536 | `6b901b06f693` |
| JIT layers | `src/jitlayers.cpp` | 134364 | `56e30bb6034a` |

Verified symbols:
- `Compiler/src/ssair/ir.jl`:
  - `L6: struct CFG`
  - `L302: struct InstructionStream`
  - `L478: struct IRCode`
  - `L796: struct CFGTransformState`
- `Compiler/src/ssair/verify.jl`:
  - `L141: function verify_ir(ir::IRCode, print::Bool=true,`
  - `L463: function verify_linetable(di::DebugInfoStream, nstmts::Int, print::Bool=true)`

Pipeline boundary notes:
- Julia's compiler lives in `Compiler/src/` (Julia code) targeting `IRCode`, validated by `verify_ir`, and handed off to `src/codegen.cpp` / `src/jitlayers.cpp`. External IR injection must respect method tables, world age, GC roots, and specialization.

---

## 3. `gcc-mirror/gcc` @ `74a0d3448b53d1b04d9b54ba88914dc107c43ca4`

| Stage | Path | Size (bytes) | Blob SHA |
|---|---|---|---|
| Fortran parser | `gcc/fortran/parse.cc` | 222583 | `30b5fbb15c94` |
| Fortran semantic resolve | `gcc/fortran/resolve.cc` | 635215 | `11a2e89c4615` |
| Fortran → GENERIC | `gcc/fortran/trans.cc` | 83582 | `7afe396234fa` |
| Declarations / ABI | `gcc/fortran/trans-decl.cc` | 295877 | `8809071767fe` |
| Gimplification | `gcc/gimplify.cc` | 706554 | `1140bb9f64b1` |
| GIMPLE CFG | `gcc/tree-cfg.cc` | 309066 | `7e896647af97` |
| Pass manager | `gcc/passes.cc` | 91785 | `8b64f2ded34e` |
| GIMPLE → RTL expand | `gcc/cfgexpand.cc` | 227876 | `637a5a75cd1f` |
| Plugin API | `gcc/plugin.h` | 6574 | `00a8de8ec90f` |

Verified symbols:
- `gcc/plugin.h`:
  - `L68: struct plugin_name_args`
  - `L95: typedef int (*plugin_init_func) (struct plugin_name_args *plugin_info,`
  - `L100: extern int plugin_init (struct plugin_name_args *plugin_info,`
  - `L130: extern void register_callback (const char *plugin_name,`
- `gcc/passes.cc`:
  - `L125: execute_pass_list (cfun, m_pass_build_ssa_passes_1->sub);`
  - `L126: execute_pass_list (cfun, m_pass_local_optimization_passes_1->sub);`
  - `L914: pass_manager::register_pass_name (opt_pass *pass, const char *name)`
  - `L1480: register_pass (struct register_pass_info *pass_info)`

Pipeline boundary notes:
- GCC exposes plugin pass hooks via `plugin_init` / `register_callback` / `register_pass`, but constructing raw GIMPLE requires GCC internal headers and GPL-compatible licensing review before shipping modified or linked components.

---

## 4. `llvm/llvm-project` (Flang) @ `a60aa0d81a4e8a6c5985da69334dd0ae30bf6fa6`

| Stage | Path | Size (bytes) | Blob SHA |
|---|---|---|---|
| FIR operations | `flang/include/flang/Optimizer/Dialect/FIROps.td` | 159820 | `a6ed3af901fc` |
| FIR types | `flang/include/flang/Optimizer/Dialect/FIRTypes.td` | 23340 | `1cb98eb79b01` |
| HLFIR operations | `flang/include/flang/Optimizer/HLFIR/HLFIROps.td` | 79412 | `dfda057d0fa7` |
| PFT → HLFIR/FIR bridge | `flang/lib/Lower/Bridge.cpp` | 364830 | `d1510bf097c7` |
| FIR → LLVM dialect | `flang/lib/Optimizer/CodeGen/CodeGen.cpp` | 247222 | `6e970290b3f2` |
| Pass pipelines | `flang/lib/Optimizer/Passes/Pipelines.cpp` | 27106 | `4118bb8bbf3d` |
| Frontend invocation | `flang/lib/Frontend/CompilerInvocation.cpp` | 93382 | `bba556c4a283` |
| Frontend actions | `flang/lib/Frontend/FrontendActions.cpp` | 59392 | `971213ee8f13` |

Verified symbols & call path:
- `flang/lib/Frontend/FrontendActions.cpp`:
  - `L213: fir::support::loadDialects(*mlirCtx);`
  - `L214: fir::support::registerLLVMTranslation(*mlirCtx);`
  - `L223: if (this->getCurrentInput().getKind().getLanguage() == Language::MLIR)`
  - `L229: mlir::parseSourceFile<mlir::ModuleOp>(sourceMgr, mlirCtx.get());`
  - `L231: if (!module || mlir::failed(module->verifyInvariants()))`
  - `L809: fir::createMLIRToLLVMPassPipeline(pm, config, getCurrentFile());`
  - `L841: llvmModule = mlir::translateModuleToLLVMIR(*mlirModule, *llvmCtx, moduleName);`
  - `L1427–L1434: Backend_EmitFIR` / `Backend_EmitHLFIR`
- `flang/lib/Optimizer/Passes/Pipelines.cpp`:
  - `L136: fir::createFIRToLLVMPass(options)`
  - `L328: void createHLFIRToFIRPassPipeline(mlir::PassManager &pm,`
  - `L466: void createDefaultFIRCodeGenPassPipeline(mlir::PassManager &pm,`
  - `L573: void createMLIRToLLVMPassPipeline(mlir::PassManager &pm,`

Pipeline boundary notes:
- Flang is the only evaluated target with a **first-class, parser-level IR ingestion path** (`Language::MLIR`), verified end-to-end in R0.4 (`I04`) and R0.5 (`I05`).
