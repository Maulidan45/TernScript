# Alpha.67 recovery checkpoint (not a release)
The cloud computer was reinitialized; the in-progress alpha.67 full source and
alpha.65 soak's final report could not be located. Exact alpha.66 release from
Library was restored (5,407 members; all dist hashes checked). Rust 1.89.0
was reinstalled from official distribution, using checksum verification for
the rustup installer. No existing Akalira files were modified.

Reconstructed a bounded, typed resource CFG validator independently of the AST.
It checks initialization, moves, drops/transfers, typed Some construction,
consuming match, matching branch/loop state, leak-free returns, invalid edges,
unreachable blocks, and size budgets. 11 targeted Rust tests passed. This is
not connected to the current compiler's AST or codegen; alpha.66 behavior
remains the baseline. No alpha.67 release or new language support is claimed.

Next: implement distinct HeapOption payload types (Text and List<Int/Float/Bool>),
separate from copyable variants, explicit context-typed constructors in binding,
assignment, return and formal arguments. Consuming match transfers exactly
one owner to its Some binding; None is an empty handle. No heap loans/raw
handles/wire serialization/nested copy records or async escape. Integrate
actual typed AST resource-flow lowering and run native/Wasm positive/negative,
parity, security and platform tests before any release. Preserve main alpha.66
archive intact. Alpha.66 fresh two-hour local synthetic rehearsal started at
05:13 WIB; prior alpha.65 last observed 26,370 requests, zero errors,
six restarts, but interrupted and final outcome unknown.

## Second recovery checkpoint
Reconstructed contextual owning Option syntax, semantic type distinction,
ownership and zero-handle LLVM lowering, explicit consuming match, typed
cleanup, Some/None in explicit bindings/returns/formal arguments, async
effect denial and separate copyable shapes. Compiler Clippy passed.
Stage emitter linked exact restored .66 runtime and Wasm host:
84 actual emit/link/run/denial operations, including 18 real executes
across 3 profiles on native and Wasm. No full CLI regression or independent
CFG integration yet. The previous recovery checkpoint's standalone CFG
validator remains unchanged; the next step is AST lowering and exact joins.

## Third recovery checkpoint
Added typed AST -> bounded resource CFG lowering after existing ownership
verification. This independently checks owning Option lexical slots,
move/Some/None, call transfers/results, matching transfers to ordinary
Text/List ownership, early returns, scopes, branches/short-circuit, loops,
and exact availability at joins. It is deliberately not full-program MIR
or LLVM's lowering source. Legacy non-Option bodies are skipped.
17 Rust tests pass (including a 5,184-pair independent state-model check
and five real AST cases). Clippy pass. Initial stage test rejected a
short-circuit consumption due to the new exact-join rule, as designed;
positive fixture now consumes temporary values on the conditional RHS,
and explicit branch/short-circuit mismatch denials added. 88 stage
operations pass, including 18 real native/Wasm executions. Actual CLI
build and full release gating remains pending. A native browser-scalar
preview test was added (check accepts, run denies); not yet run here.

Second cloud reset: exact .66 ZIP and draft03 patch were restored from Library.
Version bumped to .67, pinned Rust/toolchain reinstalled. Full fresh source
workspace Clippy and Rust tests passed: 220 passed, one pre-existing ignored.
Release workspace, compiler Windows IR example, browser target and native
compact DB/full archives built from exact .67 source. New native/Wasm CLI
checks passed again: 69 Option operations, 79 heap loan, 41 reborrow, 68 Text.
One resource-heavy Wasm List capacity test timed out during other tool
builds; baseline differential and unchanged suite retry are required before
claiming complete regression.
