# Progress log — 0.1.0-alpha.5
Date: 2026-12-29 WIB. Alpha.1–4 remain separate verified checkpoints.

## Implemented and verified in alpha.5
- Token-preserving formatter: raw strings/comments and physical newlines retained, complete lexer-stream equivalence checked, stable formatting and fallback. CLI fmt check/stdout/explicit atomic writes, bounded project traversal, malformed source left untouched.
- Conservative nonmutating lint for unreachable private function, never-mutated var and unused import; stable JSON warnings and deny-warnings option. Build refuses replacing source, manifest or lock (including hardlinks and symlink outputs).
- Real stdio JSON-RPC LSP: Content-Length framed bounded requests, file URI/workspace checks, full-sync unsaved entry buffer, compiler diagnostics, basic completions (incl incomplete std import), typed hover, document symbols, token-preserving format edits, close/shutdown. Actual protocol integration test passed. Imported modules read disk; no full workspace index or parser recovery. No user program execution on editor open.
- Local unpublished VS Code extension, syntax highlighter, language config and dependency-free stdio client; local VSIX archive checked and JS syntax verified. Actual GUI extension host not tested. Verified compiler Linux; Windows use Remote WSL, not native compiler.
- Offline direct project-contained local packages: exact numeric version and canonical path, source/manifest SHA-256 lock mandatory, snapshot passed to module loader, no symlink/transitive/non-std package imports or package-owned capability grants. pkg add/list/lock/remove, deterministic .ternpkg pack/offline install, tamper/duplicate/path/version/permission rejection verified. No registry/network or signing. Separate builds of same locked native project yielded byte-identical executables on actual Linux.
- 136 Rust tests passed (125 native integration, 5 frontend, 4 formatter, 2 manifest), 36 native/Wasm differential, 24 actual task runtime tests, 3 TernScript language tests. LSP protocol, package lock/archive, HTTP/JSON/SQLite and both Wasm UI host suites passed. Rustfmt, Clippy warnings denied, offline release build with vendored dependencies. Unsigned Cargo-only SBOM 70 components.
- Narrow benchmark alpha.5: native Hello World 14,376 bytes, p95 1.324 ms (100 warm process starts); C baseline 14,376 bytes, p95 1.319 ms; Wasm 163 bytes excluding bridge. Local typed HTTP API 800/800 correct, 8 concurrent local clients, 3,694.57 req/s, p95 5.659 ms, binary 649,720 bytes. No TLS, database, external network or production soak. Run-to-run variation is expected.
- Real browser host not verified: cloud browser declined local data URL under its protocol policy, prior loopback blocked. Wasm simulated DOM suites remain verified. No bypass attempted. Standalone HTML included for local browser testing.

## Prior verified capabilities
- Static scalar inference, static strings, value arrays/records, checked arithmetic/indexing, LLVM native/Wasm, local modules and std.math.
- Scalar Option/Result/match; affine stack scalar Owned<T> and lexical loans, flow checker. Conservative transitive effects, strict manifest and runtime operator grants.
- Native structured timer/channel tasks, cancellation; typed HTTP loopback Int-path JSON API and callback; actual SQLite in-memory; reactive bounded Wasm host.
- AI-readable JSON AST/symbols/effects, language tests and unsigned dependency inventory.

## Still incomplete toward 1.0
- Heap ownership/lifetime inference, dynamic/owned strings, generic/nested aggregates, closures/traits, parser recovery, standalone typed ownership IR, comprehensive optimization, native Windows/macOS/ARM.
- General futures, async I/O/TLS/HTTP2/WS, generalized routes/requests/response serialization, auth, database persistence/PostgreSQL migrations.
- Declarative TernUI components, full browser verification, richer reactivity/router/forms/SSR/hydration and shared full-stack schema.
- Remote registry/transitive version solver, full semantic LSP/IDE verification, signatures, advanced lints/formatter.
- Comprehensive conformance, platform CI, performance/security review and 72-hour soak. Never call this production-ready.

Next: standalone typed lowering/ownership IR, heap-owned strings or safe value buffers and generalized types; richer full-stack contracts and genuine browser/OS target validation when available. Continue through tested checkpoints.
