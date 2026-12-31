# Progress log — 0.1.0-alpha.19
Date: 2026-12-29 WIB. Alpha.1–18 remain separate checkpoints.

## Implemented in alpha.19
- Explicit native serve_routes_tls and serve_routes_tls_auth reuse static mixed route table, network_tls root permission and operator listen grant, additional bearer as needed. HTTPS transport marker in export/embedded frontend grant/client prevents downgrade. Authenticated routes still denied to direct Wasm.
- Maintained pinned Rustls 0.23.49, ring 0.17.14, rustls-pemfile 2.2.0 and zeroize from official registry, 19 new vendored locked dependencies merged/checksummed without modifying prior vendor. Classical TLS1.2/1.3 only, configured HTTP/1.1 ALPN, no early data/session resumption. Private operator cert/key files through anchored no-follow ownership/link/size checks, bounded up to eight certs and one private key, startup matching, no secret logs/browser or plaintext fallback. Client verifies trust/expiry/hostname.
- Shared TCP transport now absolute deadline before every underlying read/write including Rustls internal calls, separate 3s handshake, read and write deadlines, TLS buffer limit, close_notify, failure closes socket (no HTTP plaintext), safe access metadata status0 on failed handshake. Existing plaintext/native bearer retained, loopback only. Local HTTPS notes example with ephemeral cert and verified Python CLI.

## Prior capabilities
See docs/PROGRESS-alpha18.md: LLVM native/Wasm nested copyable types, affine Text native/Wasm and DOM, native owned HTTP/SQLite, dedicated typed Wasm Text API, static mixed multi-route, persistent atomic bounded transactions, bearer auth, safe metadata logs, bounded tasks, local package/fmt/lint/LSP/VSIX, verified ZIP and restore.

## Still incomplete toward 1.0
- General heap aggregates and lifetimes, nullable owned payloads, whole-program MIR/optimizer, native Windows/macOS/ARM.
- General transaction errors/loops, remote/multiwriter DB, async general I/O/networking, HTTP2/WS, public TLS/ACME, multiuser identity/authorization, middleware/rate limiting, handler CPU sandbox and production observability.
- Rich TernUI components/forms/router/SSR/hydration, actual browser GUI certification.
- Remote registry, transitive solver, complete IDE, signed multiplatform releases, independent security audit and representative 72-hour soak. Full 1.0 not ready.

## Verified alpha.19
153 Rust plus 53 real TLS checks: verified TLS1.2/1.3, protected actual native API, mismatch/invalid credentials and grant denial before binding, client certificate trust/hostname mismatch and no plaintext downgrade, h2-only failure, stalled handshake and encrypted drip-feed header deadlines, HTTPS-origin frontend contract enforcement. All previous 91 bearer,62 transactions,52 routes,18 Text API,31 Wasm Text etc. regressions, offline format/lint/build, examples, LSP/package and dist checksum passed. 86 Cargo SBOM components. Next: bounded parallel connection transport, serialized application dispatch to preserve affine and DB semantics.
