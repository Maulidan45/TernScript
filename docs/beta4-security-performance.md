# Beta.4 security and performance candidate

This is an internal, isolated application-level review, not a third-party
penetration test or distributed denial-of-service certification. The existing
native authentication, grants, route contracts, resource budgets, database
connector constraints and explicit deployment trust boundary remain in place.

## Reproduced gateway findings and controls

- With a finite 12-connection backend, the beta.3 gateway forwarded even a
  syntactically valid but incorrect bearer to the child. The local regression
  failed on the twelfth attempted wrong-token request because the backend
  exhausted its finite lifetime. Beta.4 compares the fixed-size bearer with
  `timingSafeEqual` before consuming a gateway request slot or forwarding a
  native request. Native authentication remains independent defense in depth.
- A client previously could hold an admitted slot awaiting body completion.
  Beta.4 rejects invalid credentials and invalid GET framing early, closes
  rejected request connections, and applies an elapsed-time body deadline
  (3 seconds), separate from Node's periodic timeout checks. It releases
  request slots when a client disconnects, and bounds the upstream operation
  to 5 seconds with a single result callback. These controls do not undo a
  write that has already reached the database if a client disconnects.
- The gateway continues to cap 32 in-flight native requests and 64 TCP
  connections per instance, 64 KiB request/response body and 8 KiB headers;
  upstream loopback and static route restrictions remain. Native HTTP budgets
  are unchanged. Scale out via separately tested infrastructure, not an
  unbounded per-process resource claim.

## Acceptance

`tests/test_gateway_beta4.py` uses a real generated native application, exact
SQLite notes, synthetic credentials and ephemeral loopback ports only. It
checks wrong bearer isolation with a finite backend budget, rejected GET body
framing, 32 stalled authenticated uploads, overload admission and health,
absolute timeout recovery, client disconnect recovery, actual concurrent
SQLite reads and durable restart. The old beta.3 executable fails the new
regression before the fix. Results are measured in CI and on the exact local
candidate. The existing full native/Wasm/database/security/installer matrix
must remain green, including real Windows database tests and isolated actual
Docker builds. The existing Vercel Preview is beta.3, not proof of beta.4.

Run the existing `benchmarks/long_run_beta1.py` on the candidate for a 60-second
bounded local Todo workload of mixed writes and parallel reads, report real
request count, latency, memory and final data integrity; do not call it a 72h
soak or claim millions of simultaneous connections tested. Beta.5 is the
release-candidate stress and freeze gate, not a numerically automatic stable
release. Independent audit and unverified deployment platforms remain open.
