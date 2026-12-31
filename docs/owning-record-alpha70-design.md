# Alpha.70 candidate: affine user-defined records

Goal: move beyond owning variants towards general resource-safe data models
without adding a second, Rust-like syntax. Preserve the existing copyable
record representation and generated IR exactly for previous programs.

Start with a **restricted immutable owning record**: at least one owning
Text, typed List, or bounded owning Option/Result field, scalar leaves for
the rest; only explicitly typed constructors, no inferred implicit copy,
no loans/array/wire/async escape, no recursive record references. Nominal
record ID remapped through modules and locked packages. Do not treat owned
records as ValueItem or is_copy_value; use separate affine type identity
and frame-budget accounting. Ordinary record types and contracts unchanged.

Design the consuming elimination first: explicit whole-record unpack
(e.g. destructuring after `move(record)`, syntax to be selected consistent
with existing TernScript; avoid partial moves/implicit field copying).
Transfer each resource once; scalar fields may be copied only from a
consumed record or safely read through an explicitly read-only validated
scope. Do not allow independently movable field aliases before the
resource CFG can model partial availability. All field initializers use
existing contextual ownership rules. Drop unconsumed owners in reverse
order, moved whole record zeroed, and recursively dispose nested variants.
Resource CFG slots must carry exact nominal shape and field type identity;
verify construction, destructure, moves, joins, return/loop, cleanup and
budget. Reject cycles, forged field names, duplicate fields, partial
move/borrow escapes, type mismatches and hidden owner wire/async uses.
Before accepting any syntax, compare candidate design against existing
master prompt and current compiler architecture; if record work is too
broad for one coherent gate, isolate first verified useful subset with
real compile+execute tests, not empty alpha churn.

Stage native/Wasm three profiles, actual CLI module and package tests,
negative ownership and memory-counter tests. Cross-link Windows, run
ARM64 QEMU, preserve old IR and diagnostics, then exact release build,
full source+post+packages and verified backup. User wants production
1.0; generalized resource models, safe async I/O, actual hardware,
independent audit and unchanged 72h soak require separate real evidence.

## Concrete integration approach (candidate)
Use explicit `own struct` declaration (e.g. `own struct Message { body: Text, count: Int }`)
and whole-record consuming destructure `let {body, count} = move(message)`.
This keeps ordinary `struct` semantics and diagnostics unchanged; do not
auto-reclassify existing structs. First design one nominal owning kind
`Ty::OwnerRecord(id)`, with explicit parser classification and record
declaration bit; ensure imported qualified type identity cannot be silently
treated as copyable. One option is to require qualified annotation
`Own<module.Name>` on imports or resolve nominal ownership at project merge;
choose the syntax that preserves existing module import remap behavior.
Avoid invalid mixed copyable aggregate containing an owner record and avoid
cycles at parse/analysis. Keep owning records out of ValueItem/CopyShape
and wire/contracts, compile-time capability checks recursively inspect
their field list for Text/List. Use bounded scalar/owner/affine variant fields,
no owner-record nesting first. LLVM named struct layout same typed fields,
distinct resource kind, recursively drop all active fields, zero on move.

Destructure must evaluate an explicit move of a named owner, require all
fields exactly once (allow underscore discard only with explicit field
position/name, no silent omission), allocate bindings with precise field
types and transfer each owner. A new StmtKind requires auditing every
match in syntax/formatter/lint/effects/async/resources/modules/semantic/
ownership/affine CFG/codegen/browser. Parameter annotations, return,
constructor, field identity, move and destructure must be nominally exact;
deny direct owner field reads/writes and implicit copies. Prefer one
coherent fully tested feature over partial syntax scaffolding release.

Actual stage uses existing named constructor parentheses, e.g. `Message(body:text.new("Halo"),count:42)`. Qualified owning record type annotations use `Own<module.Name>` and resolve exact nominal identity.
