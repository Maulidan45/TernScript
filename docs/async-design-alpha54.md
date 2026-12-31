# Alpha.54 next milestone: structured reusable async work

Today: private no-argument Unit async functions lowered into resumable
native states; top-level timer/FIFO channel send/receive, 64 tasks,
16 channels of 8 slots, bounded group deadline and 65536 steps.
HTTP transport workers are concurrent but application callback dispatcher
is serial. Synchronous loops/recursion and blocking DB/HTTP/UI, nested task
groups, owner/heap await frames are intentionally denied. Do not remove
the safety guard to advertise general concurrency.

Concrete high-value milestone: typed context-bearing task groups, akin
to TernUI context callbacks. Private synchronous-step async fn(Int)->Unit
with explicit `task.run_int(worker, context, ...)` or equally concise
typed syntax; optional group deadline. Multiple instances of one function
receive distinct exact signed64 values, copied to owned frame, retained
across awaits, no shared stack or mutable cross-task references. Old
`task.run(fn(),...)` / run_for zero-arg ABI remains supported. New
compiler-owned bounded descriptor table with initial context and checked
frame layout; runtime validates descriptor count/slots before allocation.
Inspect compiler async_check/semantic/modules/codegen/effects and
runtime/task. Reject mixed incorrect arity/type, async direct calls,
native-only and permission denial, nested or transitive blocking tasks.
Avoid dynamic raw callback pointers or unbounded alloca/descriptor counts.
Respect evaluation order and exact signed64 context.

If practical in the same coherent milestone, allow top-level structured
async while/branch continuation through explicit state graph, **only**
if every iteration/transition returns to the scheduler and is charged
to step/deadline budget; lexical locals persisting across await need
correct distinct frame slots and cleanup. Do not allow general running
synchronous loops in a cooperative step. If not yet safe, honestly
limit to parameterized tasks + existing top-level suspend points. Separate
testable scheduler improvement may follow. No claim of production async
IO or parallel application callbacks without actual verified design.

Actual native tests: same worker bound multiple times, independent
context across sleep/send/recv and concurrent parameter evaluation order,
64 group bounds, signed64 endpoints, timeout/deadlock, resource limits,
wrong arity/type/function target/module, old async regressions, no stale
frame after cancellation/restart, bounded resource footprint. Keep
critical release path moving; group complementary changes when safe and
verified, rather than chase numeric alpha stages. See release-gates.md.
