# Alpha.53 next milestone: routed native SSR + scoped Wasm hydration

Already verified: typed integer path routes GET/POST, separate escaped
SSR GET_PAGE (no script, strict hashed inline CSS CSP), SSG, mixed
same-origin local dev proxy, native persistence and compiled frontend.
Alpha.52 adds reusable contextual components and generated-subtree
lifecycle. Do not weaken existing GET_PAGE/SSG CSP or expose auth tokens.

Concrete useful next feature: an explicit opt-in hydrated native page
route (e.g. `GET_HYDRATE`) with bounded strict JSON document fields and
fixed same-origin compiled UI entry/anchor, plus exact route metadata.
A local demo can be an SSR-rendered title, paragraph and initial signed64
counter with generated fixed id(s), then Wasm reads exact existing value,
binds reactive signal, mounts a contextual click handler on a granted
root, and enhances existing DOM without duplicating/replacing content.
Server value remains visible when JS disabled. No arbitrary HTML/JS,
dynamic script URL, user-controlled IDs/attributes/inline event handlers,
untrusted origin or operator creds. Browser hydration only changes view;
client DOM state never establishes authority for server writes.

Inspect compiler semantic/contracts/codegen route-table mode, runtime
http/src/typed.rs response content-kind/CSP and mode validation, shared
runtime/json/src/page.rs strict render_dynamic (and fixed static renderer),
tools/cli/src/dev.rs/dev_runner.mjs/dev_media.mjs, targets/web/contract-
client.mjs, tests/test_ssr.py/hybrid_browser.py/dev_media. Add explicit
separate route kind/manifest grant and exact contract metadata; default
GET_PAGE and static SSG remain script-free. Fixed same-origin
/app.mjs and /app.wasm served only by existing opt-in local dev assets,
dedicated strict response CSP with script-src 'self' 'wasm-unsafe-eval',
hashed CSS, connect-src 'self', no inline script or arbitrary URLs.
Verify dev media type/status/CSP checks for both route kinds, contract
client continues to reject HTML, raw upstream arbitrary headers/scripts
not blindly reflected. Use fixed root prior to invoke. If whole SSR
hydration is too complex for one milestone, implement a coherent safe
routed enhancement with exact limits and clearly describe pending work.

Real Chrome: JavaScript disabled SSR first paint; normal JS loads exact
same-origin assets and hydrates two different numeric path IDs; no duplicate
root/content, exact Int64 if possible, literal HTML remains text, navigation
and browser Back, interactive event context, teardown. Test malformed/
oversized schema, unknown/nested path, route collision, invalid permission,
forged CSP/content-type, denied external script/request and unchanged
strict GET_PAGE, auth and dev constraints. Measure Wasm + compressed/raw
assets, no framework dependency. Keep final release gate rehearsal separate
(see release-soak-plan.md); do not call Beta/1.0 before evidence.
