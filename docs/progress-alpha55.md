# Progress log — 0.1.0-alpha.55
Date: 2026-12-29 WIB. Alpha.1–54 remain prior checkpoints.

## Implemented and tested
- Explicit `http.serve_routes_tls_users` with static loopback port and
  1..16 exact named routes; mandatory TLS, independent root and operator
  grants. Protected auth file (1..64 unique canonical Int64 principal
  IDs, 64-character lowercase hex tokens, declared METHOD:/prefix
  scopes). Named permission unaffected by route order. Authentication
  constant-time comparison across all rows; 401 for invalid credentials
  and 403 for known forbidden route before request body. Health requires
  auth; "-" grants health only. No raw secret passed into app.
- Synchronous typed callback user:Int first (runtime trusted), then
  path id and optional typed record or owned Text. Internal principal
  scope resets on callback return; fail closed outside authorization.
  Legacy routes retain prior ABI. Browser direct auth still denied.
- User rate bucket per registered principal, default 20/s burst20,
  optional strict limits; serial dispatcher before optional global rate
  and fuel. No attacker-key map, no automatic tenant data filter.
- Complete scoped_users example with explicit SQLite owner-qualified
  query/write, separate private credential setup and TLS client.
- 196 actual source + 196 dist checks for authorizations, no cross-tenant
  data, route reorder, parallel clients, limits, credentials, grants,
  legacy compatibility, 64 users and pre-body denial. 176 Rust workspace
  tests, controlled HTTPS fixture, Clippy/Rustfmt, LSP. During the
  broad source suite, one heavy Wasm capacity test hit harness wall-clock
  45s timeout; reran that unchanged suite and all 102 checks passed.
  No skipped assertions or runtime limits changed.
- Compiler2,509,296 B (+8,192 vs alpha.54); new scoped server3,949,232 B,
  measured existing HTTP hybrid and Firestore API each +8,192 B,
  Todo/hydrated each +12,288 B, other tracked files unchanged.

## Remaining
Next docs/footprint-design-alpha56.md: measured optimization of package and
runtime size vs throughput, RSS and actual browser/DB/server workloads,
not only compressed bytes. Registry/signing, actual platform CI, general
language/MIR/heap/async/deployment gates, independent security review,
actual 72-hour unchanged eligible candidate soak. Scoped user subset is
local TLS only, no production identity/session lifecycle or certification.
