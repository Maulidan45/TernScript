# Alpha.52 TernUI reusable components (planning, not implemented)

Current UI is native compiled Wasm with an explicit host root, bounded
DOM creation, safe textContent, static CSS classes, signals and zero-argument
event callbacks. Existing reference UI repeats handlers per element/slot.
Goal: reuse one typed component and event handler for different instances
without raw HTML, dynamic JS eval, unsafe globals, duplicated scripts or
additional runtime dependencies.

Concrete first feature: a typed context-bearing click registration, e.g.
`ui.on_click_int(id, instance, handler)` where handler is a synchronous
fn(Int)->Unit. Instance ID is a copied signed64 (BigInt across Wasm, never
lossy JS Number). Keep existing on_click(fn()->Unit) semantically unchanged.
Compiler validates arity/type/effects, modules exports/remaps, new explicit
event dispatcher or safe mixed typed table, Wasm imports/host verification,
lifecycle and handler limits. Don't pass arbitrary callback pointers or
accept event values supplied by DOM; bind immutable configured context
when registering the listener. Current host per-instance root and disposal
controls must still apply. Repeated component constructors using ordinary
functions/modules and static string element IDs can mount two or more
isolated counters (instance argument chooses explicit scoped state keys).
Example may pass parent/id/signal names as String parameters with existing
ui primitives. CSS keeps current literal safe restrictions.

If practical, add safe generated-subtree removal/remount with tracked
listener/binding cleanup, but do not remove caller-owned root/DOM or stale
signals without verified ownership model. A constrained event-context
component demo and verified lifecycle alone are meaningful. Tests should
include actual native Wasm in Chrome click two instances, independent
counter state, negative/max Int ABI, old on_click path, unauthorized root,
invalid callback signature, no numeric precision loss, capped listeners,
disposal and no stale callbacks; simulated DOM can test forged imports and
repeat removal. Measure small Wasm/frontend payload, no framework runtime
dependency. README examples should stay very simple. Keep SSR routing,
hydration and public auth for later milestones; real browser tests, not
a blanket production claim.
