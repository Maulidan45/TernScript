# Alpha.51 type/layout/memory next milestone (design, not implemented)
 
Goal: reduce developer boilerplate while preserving native/Wasm memory
bounds. Today `Ty` and `ValueItem` are Copy; ValueItem can only be scalar
or a nominal record, so direct combinations such as
`Option<Array<Int, 3>>`, `Result<Option<Int>, Int>` need wrapper structs.
Existing named-record nesting, layouts, wire schemas and native JSON
already have recursive checking. Heap owners (Text, List) are deliberately
separate affine types; do not treat them as ordinary copyable values.
 
Preferred concrete milestone: design a bounded shared representation for
nested *copyable* type shapes. Keep syntax intuitive, deterministic module
identity and compiler type inference equality. Avoid a process-global
unbounded interner or leaking allocated type nodes. The current Copy
representation may use a bounded per-compilation interner and explicit
type IDs; every parser/module merge, signature/unification, layout, LLVM
representation, introspection/schema, ownership and ABI operation must
resolve the same canonical type structure, not merely compare local IDs.
Consider an incremental bounded implementation if a full interner is too
large for one release; preserve semantic identity and explain scope.
 
Read compiler syntax.rs (Ty, ValueItem, Parser::ty/value_item, remap),
semantic.rs (Domain, unify/shape/resolved, annotations, inference),
layout.rs (MAX_WORDS 8192, MAX_DEPTH 12, MAX_NODES 8192), modules.rs,
codegen.rs and wire.rs/contracts/client_api, resource_ir.rs. Direct
recursive type nodes must have independent parser depth/resource bounds
*before* recursion; recursive by-value nominal records remain denied.
 
Actual tests: nested arrays/options/results in native and Wasm; type
inference and pattern matching; zero-length arrays; deep/large denial;
module identity and deterministic compile; misuse/wrong aggregate types;
exact nested typed JSON/Wasm adapter (where already supported), zero
inactive payload, layout/word budget, no owner aliasing or lifetime
relaxation. Keep compiler/profile size impacts measured, prior apps
unchanged. Additional foundational typed control-flow MIR/heap-plan work
may continue as another milestone if needed. Never replace a real
ownership/lifetime check with unchecked raw pointer access.
