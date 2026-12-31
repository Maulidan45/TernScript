# Progress log — 0.1.0-alpha.6
Date: 2026-12-29 WIB. Alpha.1–5 remain separate verified checkpoints.

## Implemented in alpha.6
- Native dynamic UTF-8 Text owner with bounded safe Rust registry. Language values use opaque monotonically allocated handles, not raw heap pointers. Create, independent clone, bytes/Unicode scalar counts, equality to static strings, append, print, live-owner diagnostics.
- Explicit move transfers ownership, including consuming synchronous parameters and return values; lexical read-only/exclusive mutable Text loans cannot escape. Compiler inserts deterministic reverse-allocation-order releases for scope exits, early returns, replacement, and each repeating loop iteration; moved slots cleared to zero. Runtime traps stale/double release and caps payload to 1 MiB/object, 64 MiB total logical payload, 1024 live owners (not RSS). Fatal runtime errors terminate rather than unwind. Text is native-only, forbidden in async-reachable code; no generic heap payloads or loan-returning interfaces.
- Real LLVM-independent typed Text instruction lowering in compiler/src/resource_ir.rs, consumed by native codegen; context JSON exposes text_ir (operation, typed operands, result). This is a resource-expression plan, not full standalone control-flow MIR. Drop placement still in LLVM lowering.
- Added Text to std imports, effects, lint mutation tracking, LSP completion and VS Code highlighter; optional standalone runtime libtern_text.a, combined runtime linking.
- New tests exercise UTF-8, moves, self-move, branch joins, early returns, loops, borrow rules, recursive consuming transfer, independent clones, invalid interfaces, all three optimization profiles, allocation budgets, combined SQLite/task runtime, deterministic generated resource programs, typed plan and deterministic emitted cleanup.

## Prior verified capabilities
- Static scalar inference, static strings, value arrays/records, checked arithmetic/indexing, LLVM native/Wasm, local modules and std.math.
- Scalar Option/Result/match; affine stack scalar Owned<T> and lexical loans, flow checker. Conservative transitive effects, strict manifest and runtime operator grants.
- Native structured timer/channel tasks, cancellation; typed HTTP loopback Int-path JSON API and callback; actual SQLite in-memory; reactive bounded Wasm host.
- AI-readable JSON AST/symbols/effects, language test runner, token-preserving fmt, conservative lint, offline local packages/lock/archives, actual stdio LSP, initial VSIX and unsigned Cargo dependency inventory.
- Real browser host not verified: cloud browser declined local data URL under protocol policy; prior loopback blocked. Wasm simulated DOM verified. Standalone HTML included.

## Still incomplete toward 1.0
- General heap ownership/lifetime inference, nested/generic aggregates, closures/traits, parser recovery, standalone whole-program typed control-flow MIR, comprehensive optimization, native Windows/macOS/ARM.
- General futures, async I/O/TLS/HTTP2/WS, generalized routes/requests/response serialization, auth, database persistence/PostgreSQL migrations.
- Declarative TernUI components, full browser verification, richer reactivity/router/forms/SSR/hydration and shared full-stack schema.
- Remote registry/transitive version solver, full semantic LSP/IDE verification, signatures, advanced lints/formatter.
- Comprehensive conformance, platform CI, performance/security review and 72-hour soak. Never call this production-ready.

Next: typed full-stack schema/JSON response, then request types and bounded request-body handling; keep release gates explicit. For prior results see docs/PROGRESS-alpha5.md.

## Verified alpha.6 results
139 Rust tests, 47 new native Text/negative cases, 36 native/Wasm differential, 24 task runtime cases and 4 language test files passed. Rustfmt/Clippy, offline release, typed resource plan and effects JSON, all earlier package/LSP/HTTP/SQLite/Wasm simulated UI regressions passed. Dist SHA-256 checks passed; unsigned Cargo SBOM 71 components. Short loopback benchmark 800/800, 8 clients, 4969.44 req/s, p95 3.935 ms; no TLS/DB/external network/production soak. Native Hello 14,376 bytes, p95 1.135 ms (C 14,376 bytes, p95 1.099 ms); Wasm 163 bytes excluding bridge.
