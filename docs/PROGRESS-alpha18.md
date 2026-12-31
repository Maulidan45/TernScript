# Progress log — 0.1.0-alpha.18
Date: 2026-12-29 WIB. Alpha.1–17 remain separate checkpoints.

## Implemented in alpha.18
- Explicit native http.serve_routes_auth same static table, root permissions.network_bearer=true and listen grant, independent operator file. Extra network.auth effect; package grants prohibited. Contract adds authentication:bearer, direct Wasm API binding and JS host/client deny operator bearer routes.
- Secret loader reads canonical absolute private Linux file via anchored no-follow directory descriptors, parent owned0700, single-link owner0600 regular file, no symlink/FIFO/hardlink, bounded 64 hex digits + optional newline. Startup fails closed before binding, no token in source/metadata/logs. Pinned subtle2.6.1 verified against registry checksum, bundled offline, constant-time content comparison (not end-to-end side-channel certification).
- Strict authorization after bounded header parsing before additional body reads/decode/handler. Missing/wrong Bearer gets fixed 401 + WWW-Authenticate; duplicate headers rejected, health protected. Ordinary loopback routes unchanged. Optional metadata-only JSON access log (sequence, status, duration, response bytes, protected/written), no raw path/headers/body/token. Example authenticated local notes API and synthetic secret generation / private-file CLI. Native server still loopback plaintext; no public deployment or browser secret.

## Prior capabilities
See docs/PROGRESS-alpha17.md and earlier checkpoints: LLVM native/Wasm nested copyable types, affine Text native/Wasm/DOM, native owned HTTP/SQLite Text, dedicated typed Wasm Text API, multi-route native listener, atomic persistent application transaction subset, bounded tasks, local packages/fmt/lint/LSP/VSIX, verified portable checkpoints.

## Still incomplete toward 1.0
- General heap/lifetimes, nullable owned payloads, whole-program MIR/optimizer; native Win/macOS/ARM.
- General transaction errors/loops/multiwriter/remote DB, generalized async networking, TLS/HTTP2/WS, multiuser authorization/middleware/logging/observability and rate limiting, handler CPU sandbox.
- Rich TernUI forms/router/components/SSR/hydration, actual browser GUI certification.
- Remote registry, transitive solver, complete IDE, signed multiplatform releases, independent external security audit and representative 72-hour soak. Full 1.0 not ready.

## Verified alpha.18
153 Rust and 91 actual bearer authorization/file/contract/HTTP/denial-before-body/persistence/log secrecy checks. Vetted fixed-length comparison pinned with verified registry checksum, 67 Cargo SBOM components. All previous transaction/route/Text/Wasm/HTTP/store/async/package/LSP tests pass; offline fmt, Clippy, release and binaries/checksums verified. Next: explicit TLS transport using maintained TLS library and private operator TLS material, no plaintext downgrade.
