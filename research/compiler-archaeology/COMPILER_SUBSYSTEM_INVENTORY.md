# Compiler Subsystem Inventory

**Targets:** Rust `rustc`, Julia compiler, GNU Fortran / GCC  
**Baseline:** record exact upstream commits in `SOURCE_REVISIONS.md`  
**Evidence status:** initial map only; all source-level claims remain to be verified against the pinned revisions.

## Evidence legend

| Mark | Meaning | Minimum evidence |
|---|---|---|
| [OPEN] | Not inspected | None |
| [DOC] | Documentation-backed | Official documentation reference |
| [SRC] | Source-traced | File, symbol, line range, caller/callee and input/output contract |
| [RUN] | Experimentally verified | Reproducible command, toolchain revision and captured output |
| [N/A] | Not a separate stage | Explanation of where responsibility resides |

## 1. Rust — `rustc`

Primary source areas are under `compiler/`; Cargo is a build orchestrator and is not the Rust compiler.

| Order | Subsystem | Likely source area / crate | What to inspect | Initial mark |
|---:|---|---|---|---|
| 1 | Driver / CLI | `compiler/rustc`, `rustc_driver` | Option parsing, compiler entry point, requested compilation action | [OPEN] |
| 2 | Session / orchestration | `rustc_interface`, `rustc_session` | Session construction, phase sequencing, compiler state | [OPEN] |
| 3 | Lexer | `rustc_lexer` | Source character scanning, token kinds and spans | [OPEN] |
| 4 | Parser / AST | `rustc_parse`, `rustc_ast` | Token stream to AST, parser recovery and diagnostics | [OPEN] |
| 5 | Macro expansion | `rustc_expand` | Expansion order, hygiene, procedural macro boundary | [OPEN] |
| 6 | Name resolution | `rustc_resolve` | Modules, imports, paths, scopes and namespaces | [OPEN] |
| 7 | AST lowering | `rustc_ast_lowering`, `rustc_hir` | AST-to-HIR desugaring and HIR invariants | [OPEN] |
| 8 | Type / trait analysis | `rustc_hir_typeck`, `rustc_infer`, `rustc_trait_selection` | Inference variables, obligations, trait selection and errors | [OPEN] |
| 9 | Typed lowering | THIR-related compiler code | Typed/desugared body representation and consumers | [OPEN] |
| 10 | MIR construction | `rustc_mir_build`, MIR in `rustc_middle` | CFG construction, places, operands, terminators and drops | [OPEN] |
| 11 | Borrow checking / dataflow | `rustc_borrowck`, `rustc_mir_dataflow` | Move/loan analysis, region constraints and dataflow facts | [OPEN] |
| 12 | MIR optimization | `rustc_mir_transform` | Pass manager, pass ordering and MIR transformations | [OPEN] |
| 13 | Const evaluation | `rustc_const_eval` | Compile-time evaluation and interpreter boundary | [OPEN] |
| 14 | Monomorphization | `rustc_monomorphization` and codegen crates | Generic instance collection and codegen units | [OPEN] |
| 15 | Backend-independent codegen | `rustc_codegen_ssa` | Backend abstraction and lowering contracts | [OPEN] |
| 16 | LLVM backend | `rustc_codegen_llvm`, `rustc_llvm` | LLVM IR construction, optimization and LLVM API boundary | [OPEN] |
| 17 | Link / artifacts | driver and codegen support | Object emission, linker invocation and artifact packaging | [OPEN] |
| 18 | Query / incremental engine | `rustc_query_system` and related crates | Query providers, dependency graph, cache invalidation | [OPEN] |
| 19 | Diagnostics / lints | `rustc_errors` and lint crates | Spans, suggestions, error recovery and lint passes | [OPEN] |
| 20 | Tests | `tests/` | UI, MIR, codegen and incremental regression tests | [OPEN] |

### Rust source questions

- Trace the actual driver path into the compilation session.
- Identify queries that produce AST/HIR/type-check/MIR results.
- Record invariants introduced at HIR, THIR and MIR boundaries.
- Separate type-system constraints from MIR dataflow/borrow-check facts.
- Find the boundary between generic instance collection and LLVM code generation.
- Determine which codegen interfaces are stable abstractions versus LLVM-specific implementation.

## 2. Julia

Julia's compiler is coupled to language runtime behavior, method specialization, inference, garbage collection and LLVM code generation. The exact lowering implementation is version-sensitive; inspect the pinned checkout rather than assuming one development-branch layout.

| Order | Subsystem | Likely source area | What to inspect | Initial mark |
|---:|---|---|---|---|
| 1 | CLI / startup | `src/`, `cli/` | Runtime initialization, command-line modes and compilation entry | [OPEN] |
| 2 | Lexing / parsing | JuliaSyntax and parser sources | Source-to-syntax representation, tokens, spans and parser recovery | [OPEN] |
| 3 | Macro expansion | `base/` and runtime entry points | Expansion timing, hygiene and macro environment | [OPEN] |
| 4 | Syntax lowering | `JuliaLowering/` and version-specific lowering code | Desugaring, control-flow normalization and lowered representation | [OPEN] |
| 5 | Method lookup / dispatch | `src/`, `base/`, `Compiler/` | Generic function lookup, method tables and dispatch decisions | [OPEN] |
| 6 | Specialization | `Compiler/` and runtime | Specialization keys, cached code instances and invalidation | [OPEN] |
| 7 | Type inference | `Compiler/` | Abstract interpretation, inference lattice and return-type inference | [OPEN] |
| 8 | Julia IR / SSA | `Compiler/` | IR nodes, SSA values, CFG and representation invariants | [OPEN] |
| 9 | Julia IR optimization | `Compiler/` | Inlining, constant propagation, dead-code elimination and pass scheduling | [OPEN] |
| 10 | LLVM lowering | `src/` and compiler codegen sources | Julia IR to LLVM IR, data layout and calling conventions | [OPEN] |
| 11 | Custom LLVM passes | Julia LLVM integration sources | GC rooting, Julia-specific intrinsics and optimization passes | [OPEN] |
| 12 | JIT / ORC | LLVM integration and runtime sources | Compilation units, code publication and JIT lifecycle | [OPEN] |
| 13 | AOT / object emission | compiler codegen sources | Object-file output and supported ahead-of-time paths | [OPEN] |
| 14 | Runtime / GC | `src/gc.c`, runtime sources | Allocation, safepoints, roots, write barriers and exception handling | [OPEN] |
| 15 | Tests / IR tools | `test/`, compiler test utilities | Inference, IR, codegen and runtime regression tests | [OPEN] |

### Julia source questions

- Which lowering implementation is active at the pinned revision?
- What is the exact representation entering type inference?
- How are method specialization and invalidation coordinated?
- Which IR transformations require runtime/world-age information?
- How are GC roots and safepoints represented across LLVM lowering?
- What are the supported JIT and AOT artifact paths at this revision?

## 3. GNU Fortran — `gfortran` and GCC

`gfortran` is the Fortran front end integrated with GCC's shared middle end and target back end. Do not treat GCC as a Fortran-only compiler.

| Order | Subsystem | Likely source area | What to inspect | Initial mark |
|---:|---|---|---|---|
| 1 | Driver / options | `gcc/gcc.cc`, Fortran driver specs | Driver routing, options and phase invocation | [OPEN] |
| 2 | Scanner | `gcc/fortran/scanner.cc` and related files | Source form, preprocessing boundary, tokenization and source locations | [OPEN] |
| 3 | Parser | `gcc/fortran/parse.cc` and related files | Grammar, parse tree and error recovery | [OPEN] |
| 4 | Symbol / semantic resolution | `gcc/fortran/resolve.cc`, `symbol.cc` | Names, kinds, ranks, interfaces, modules and semantic checks | [OPEN] |
| 5 | Front-end translation | `gcc/fortran/trans*.cc` | Fortran constructs to GCC tree/GENERIC forms | [OPEN] |
| 6 | GENERIC / gimplification | GCC tree and gimplify sources | Generic tree representation and lowering into GIMPLE | [OPEN] |
| 7 | GIMPLE / Tree-SSA | `gcc/tree-ssa*.cc`, `gcc/gimple*.cc` | CFG, SSA construction, alias and dataflow analysis | [OPEN] |
| 8 | IPA | `gcc/ipa*.cc`, pass definitions | Interprocedural analysis, summaries and LTO-related flow | [OPEN] |
| 9 | RTL expansion | `gcc/stmt.cc`, `expr.cc`, `explow.cc`, `emit-rtl.cc` | GIMPLE-to-RTL expansion and machine-oriented operations | [OPEN] |
| 10 | RTL optimization | `gcc/rtl*.cc`, `gcc/recog.cc` | Machine-level passes and instruction recognition | [OPEN] |
| 11 | Register allocation | `gcc/ira.cc`, `gcc/reload1.cc` | Register classes, allocation and reload constraints | [OPEN] |
| 12 | Target backend | `gcc/config/<target>/` | Machine descriptions, instruction selection and assembly emission | [OPEN] |
| 13 | Runtime | `libgfortran/` | Runtime calls for I/O, allocation, intrinsics and language facilities | [OPEN] |
| 14 | Tests | `gcc/testsuite/gfortran.*` | Language semantics, diagnostics, optimization and runtime tests | [OPEN] |

### Fortran/GCC source questions

- Trace a declaration and procedure interface from parsing through resolution.
- Record how arrays, descriptors, allocatables, pointers and procedure interfaces are represented.
- Identify front-end transformations versus shared GIMPLE passes.
- Trace one loop and one array expression through GENERIC, GIMPLE and RTL.
- Identify runtime calls emitted for selected Fortran features.
- Follow one target instruction from RTL recognition to assembly output.

## 4. Cross-compiler comparison

| Concern | Rust | Julia | GNU Fortran / GCC |
|---|---|---|---|
| Source representation | Rust AST | Julia syntax AST | Fortran parser structures |
| Major lowering path | AST → HIR → THIR → MIR | Syntax → lowered Julia IR → inferred/optimized IR | Fortran front end → GENERIC → GIMPLE → RTL |
| Dominant semantic problem | Static types, traits, ownership and borrowing | Dynamic dispatch, specialization and inference | Fortran kind/rank/type/interface semantics |
| Optimization layers | MIR and LLVM | Julia IR and LLVM | GIMPLE/Tree-SSA and RTL |
| Code generation | LLVM backend (plus backend abstraction) | LLVM-based JIT and object emission | GCC target back ends |
| Runtime coupling | Rust runtime/standard libraries and panic/allocator support | Runtime and GC are tightly coupled to generated code | `libgfortran` runtime boundary |
| Research value for FABRIC | Explicit semantic lowering and ownership analysis | Specialization and inference | Shared multi-language middle end and target lowering |

These labels describe broad architectural roles, not one-to-one IR equivalence.

## 5. FABRIC design implications — hypotheses, not decisions

| Idea to investigate | Upstream evidence | Potential FABRIC value | Status |
|---|---|---|---|
| Explicit multi-stage IR contracts | Rust HIR/THIR/MIR; GCC GENERIC/GIMPLE/RTL | Keep source syntax out of optimization and backend layers | Investigate |
| Dependency-aware incremental compilation | Rust query system | Rebuild only affected semantic/codegen units | Investigate |
| Type inference and specialization | Julia Compiler | Specialize eligible system-level functions | Investigate |
| Backend abstraction | Rust codegen interfaces | Multiple code-generation targets | Investigate |
| Shared middle end | GCC GIMPLE | Multiple FABRIC language domains feeding common optimization | Investigate |
| Target descriptions | GCC target back ends | ISA-specific lowering and emission | Investigate |
| Managed runtime/GC integration | Julia | Only if FABRIC adopts managed memory | Defer decision |
| Ownership/borrow checking | Rust | Only if FABRIC semantics require static ownership guarantees | Defer decision |

No design should be adopted until source evidence, semantic fit and implementation cost are recorded.

## 6. Required evidence for every completed subsystem

1. Upstream commit SHA.
2. Exact source path and line range.
3. Entry-point function, class or pass registration.
4. Caller and callee chain for the observed path.
5. Input representation and its invariants.
6. Transformation performed.
7. Output representation and its invariants.
8. Important state, caches and dependencies.
9. Reproducible experiment and captured output, where applicable.
10. FABRIC decision: adopt, adapt, reject or defer.

A directory name or a high-level architecture diagram is not source-level proof.
