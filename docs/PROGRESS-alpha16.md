# Progress log — 0.1.0-alpha.16
Date: 2026-12-29 WIB. Alpha.1–15 remain separate checkpoints.

## Implemented in alpha.16
- Native http.serve_routes(port,limit,mode,prefix,handler,...) static 1..16 table, mixed GET/POST copyable JSON and owned GET_TEXT/POST_TEXT. Compiler reuses verified endpoint contracts and generated adapters; duplicate method/prefix, unknown/nonliteral mode, invalid prefixes, wrong handler signature, nested listeners, and manifest port denial fail closed. Separate typed numeric/Text function pointers and schema in immutable C-layout table; runtime validates table/prefixes/duplicates/exclusive callback shape and parses schemas once after grant.
- Shared strict bounded transport, POST framing validated before dispatch. Exact prefix from last slash, canonical nonnegative i64 id; unknown prefix 404, malformed id 400, method 405 with exact Allow list; GET /health reserved. Existing single-route/legacy behavior preserved. No dynamic callback pointers enter language.
- Real persistent notes native server.tern serves both POST and GET in one process and one locked private TernDB, plus numeric /version. Actual compiled Wasm frontend saves Unicode and loads on same native listener, then reruns GET after restart. Sequential legacy example remains for regressions.

## Prior capabilities
See docs/PROGRESS-alpha15.md and earlier checkpoints: LLVM native/Wasm nested copyable types, affine native/Wasm Text and scoped DOM, native owned HTTP and SQLite Text, dedicated Wasm Text API with same-origin grants and unique callback owner, bounded native tasks, local pkg/fmt/lint/LSP/VSIX, full vendor ZIP/restore.

## Still incomplete toward 1.0
- Heap aggregates and generic lifetimes, general nullable owned payloads, whole-program MIR/optimizer, native Windows/macOS/ARM.
- Transactions/multiwriter/remote DB, generalized async I/O, streaming/TLS/HTTP2/WS, auth/observability/middleware, handler CPU budgets.
- Richer TernUI components/forms/router/SSR/hydration, browser GUI certification.
- Remote registry, transitive solver, complete IDE, signed multiplatform releases, independent security audit and representative 72-hour soak. Full 1.0 not ready.

## Verified alpha.16
153 Rust and 52 real multi-route tests, including one native server both save and load, durable restart and malformed/permission cases. All previous 18 Text API,31 Wasm Text,49 DB Text,68 native Text,48 HTTP Text,22 nested wire,56 nested,15 numeric API,101 store,95 HTTP,36 other Wasm,24 task,5 Tern files and package/LSP regressions pass. Offline build/fmt/Clippy, contracts, binaries, SBOM and checksum verified. Next: restricted atomic persistent transaction grouping with explicit rollback and effect/reentry validation.
