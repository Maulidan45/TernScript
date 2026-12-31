# Progress log — 0.1.0-alpha.20
Date: 2026-12-29 WIB. Alpha.1–19 remain separate checkpoints.

## Implemented
- TERN_HTTP_WORKERS exact ASCII 1..8, default 1, invalid fails before binding. Shared connection policy for old serial and new parallel path. Scoped bounded worker slots each own one socket, bounded channels; handshake, framing/auth, read and write phases independent. Only original dispatcher executes application callbacks, preserving affine Text and SQLite thread ownership.
- Fixed total acceptance cap (includes failures), drain and join; idle timeout only when no active connections; safe completion metadata and acceptance sequence. Subsequent connection can complete while another waits on socket input or TLS handshake. No app CPU preemption, rate limit or public deployment, nor general async.
- Prior verified functionality remains documented in docs/PROGRESS-alpha19.md.

## Stable-release blockers
General heap aggregates/lifetimes and whole-program MIR, native Windows/macOS/ARM, generalized application async/remote DB, public service hardening and identities, advanced UI/SSR/hydration, actual browser and platform verification, remote registry/signed artifacts, independent security review and representative 72-hour soak. Full 1.0 not ready.

## Verified alpha.20
- Rustfmt, Clippy warnings denied, 153 Rust tests and offline release passed. 156 parallel transport checks: default/explicit serial slow-header blocking versus 2/8 workers, slot saturation, invalid configuration and grant denial, TLS slow handshake isolation, 48 concurrent authenticated durable Text writes + 48 reads, invalid bearer/no-body denial, serial owner cleanup, accepted cap and post-drain durable reopen. Test harness consumes access log concurrently.
- On this isolated loopback test, fast request with stalled plaintext peer: default 3.11s, 1 worker 2.95s; 2 workers 4.16ms, 8 workers 3.93ms. Verified HTTPS health while another TLS handshake stalled: 52.34ms. 48 authenticated durable SQLite writes in 0.636s across 8 clients/4 transport workers. These are local workload samples, not general throughput or public production claims. TLS/early body rejection can cause TCP reset after 401 header; no rejected body drain or application mutation.
- All prior TLS53/auth91/transaction62/routes52/Text API18/WasmText31/DBText49/Text68/HTTPText48/nested wire22/nested56/numeric API15/store101/HTTP95/Wasm36/tasks24/language5, full-stack/DB/contracts/package/LSP regressions passed. CI configuration now includes all major tests, but remote CI not run.
- New local microbench: native Hello14376B p95 1.269ms, C14376B p95 2.705ms; Wasm164B excludes bridge. Legacy plaintext loopback 800/800 at 2227.77req/s p95 5.78ms, API executable 973304B (larger than alpha.19: 637336B; no TLS/DB). No speed superiority or generalized memory claim.
- 86 unsigned SBOM components and verified VSIX/dist checksums. Next: address core dynamic collection ownership and runtime-size optimization, then broader frontend and release gates.
