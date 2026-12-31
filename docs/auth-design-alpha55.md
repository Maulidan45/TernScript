# Next release gate: distinct authenticated principals and bounded quotas

Today: static operator bearer, constant-time comparison, private 0600 file
inside 0700 directory, optional TLS loopback, strict header parsing, global
rate/fuel, bounded transport workers and serial application dispatch. No
end-user identity or per-principal authorization yet.

Next concrete milestone: explicit scoped multi-principal listener, preferably
TLS-only, separate opt-in compile manifest and operator grant; legacy single
bearer and unauthenticated paths must remain unchanged. Use bounded immutable
operator credential file, strict canonical grammar (e.g. 1..64 lines, each
unique positive Int64 user id + unique 64-lower-hex random bearer + bounded
route allow mask), reject invalid/duplicate/truncated/symlink/hardlink/wrong
mode and secret-bearing diagnostics. Never place key in source/JSON/URL/logs.
Validate authorization header with constant-time comparison across all
entries; invalid or missing token =>401 before body read. No trusting an
unverified client-provided identity or role. Copy only authenticated numeric
principal and allowed routes into Request; no bearer transferred into
application or response. Valid user lacking route permission =>403 before
callback. Use fixed root-only scopes/route table order, reject unknown
scope bits, define whether default health route requires permission. Per-user
rate/burst bounded (operator values canonical 1..10000); independent rate
buckets indexed by registered principal, no unbounded attacker keys and no
network thread accessing application state. Existing global admission and
fuel remain. Scope identity to application dispatcher invocation via guarded
thread-local reset on normal return, unauthorized route, and error; either
explicit typed principal callback arg or restricted http.user_id() reachable
only from authenticated handlers, no entry/async/transaction access. A
claimed ID in JSON/path must not select user identity. No auth sharing across
connections, 1..8 parallel transport sockets and serial dispatch.
Test actual controlled local TLS requests with two users, authorization denial,
per-user independence/refill/global limits, concurrency and no cross-user
identity, no bearer in request log/output/error/contract, malformed file
restrictions, legacy compatibility, route metadata and compile grants,
security adversarial framing and all existing regressions. Add complete demo
and verify sizes. Do not advertise public production identity/refresh/OAuth
or general multi-tenant DB isolation from a bounded local token fixture.
