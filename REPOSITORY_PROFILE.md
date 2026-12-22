# Repository Profile: FABRIC

## Purpose
FABRIC is the programming-language and compiler research project for GFL Versho: a language direction combining system-level programming, hardware-description capabilities, and assembly-level control.

## Intended language domains
- **System-level language:** Application and systems logic, types, modules, and explicit resource semantics.
- **Hardware-description language:** Hardware structures and behavior, introduced through a separately specified language layer.
- **Assembly-level language:** Low-level operations and target-specific control where explicit machine interaction is required.

## Compiler direction
The intended compiler architecture includes a custom frontend and semantic engine, typed intermediate representation, optimization pipeline, hybrid VM/native execution, and target-specific code generation. Integration with existing compiler infrastructures must be evidence-driven and bounded by stable interfaces.

## Ecosystem role
FABRIC provides language and compiler technology that may be used to express systems and workloads within the wider engineering ecosystem. CUPRUM can provide its reproducible build and execution environment.

## Scope boundary
FABRIC is not a general agent framework, scientific research orchestrator, or engineering tool manager. Hardware synthesis and additional target backends must be treated as separately gated capabilities.

## Suggested GitHub topics
`programming-language`, `compiler`, `rust`, `system-programming`, `intermediate-representation`, `hardware-description-language`

## Status discipline
Clearly label language proposals, compiler architecture plans, prototypes, and validated implementation. Do not imply that deferred backends or hardware synthesis are available.
