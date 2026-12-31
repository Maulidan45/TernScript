# Progress log — 0.1.0-alpha.12
Date: 2026-12-29 WIB. Alpha.1–11 remain separate checkpoints.

## Implemented in alpha.12
- Native Text contains/find, Unicode scalar half-open slice, concat, append_text (including self-append), replace. All dynamically allocated output checked against logical payload caps before expansion; invalid bounds trap. Explicit affine ownership, live named owners/loans, no implicitly copied Text; recheck earlier owner after evaluation of later scalar arguments so consuming a referenced handle is rejected statically.
- Dedicated native GET `serve_json_text` and POST `serve_json_text_post`: handler fn(Int)->Text or fn(Int,Text)->Text. POST exact object with unique text field, UTF-8, embedded NUL rejected. Compiler-generated adapter copies the bounded request span into a unique Text handle; handler consumes it; returned owner serialized via scoped trusted callback to bounded JSON writer, then dropped even when serialization fails. HTTP 400 malformed/ambiguous data, 500 oversized response, same manifest+operator grant and loopback transport. Ordinary numeric schema/Wasm Text restrictions remain. Contract exported for real JavaScript client.
- Restored alpha.11 from verified ZIP after environment reset; fixed archive bug that excluded vendored cc source directory named target. Restored matching pinned vendor files using crate and per-file SHA256. Added packaging and safe non-overwriting restore tools; vendor checksums and executable modes verified.

## Prior capabilities
See docs/PROGRESS-alpha11.md and earlier snapshots: LLVM native/Wasm nested by-value types, affine Text/ownership IR, typed full-stack Wasm API/DOM simulation/live native backend and persistent TernDB, bounded HTTP, SQLite/migrations, native bounded tasks, local pkg/fmt/lint/LSP/VSIX.

## Still incomplete toward 1.0
- Generic heap collections/affine aggregates and lifetimes, owned Text in Wasm callbacks/requests, general whole-program MIR/optimizer, native Windows/macOS/ARM.
- Remote DB, multiwriter/general transactions, general async networking, streaming, TLS/HTTP2/WS, auth/observability, route groups.
- Rich TernUI components/forms/router, SSR/hydration, actual GUI/browser certification.
- Remote registry, transitive solver, complete IDE, signed multiplatform releases, independent security audit and representative 72-hour soak. Full 1.0 not ready.

Next: broaden native owned text capabilities further or introduce explicit bounded Wasm Text resource ABI, then production hardening.

## Verified alpha.12
151 Rust tests, 68 Text native/rejection and 48 actual HTTP Text/contract/cleanup checks, including real Node client; all alpha.11 regressions, build, lint, examples, LSP and checksums passed. See docs/verification-summary.txt and detailed logs. No independent audit or production designation.
