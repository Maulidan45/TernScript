# Progress log — 0.1.0-alpha.13
Date: 2026-12-29 WIB. Alpha.1–12 remain separate checkpoints.

## Implemented in alpha.13
- Combined native Text/DB bridge: bind_text_owned, bind_int_text, query_text, query_text_int and query_text_owned. Static String SQL, prepared bound dynamic Text parameters. Named live owners/loans are borrowed non-consumingly, with scalar arguments evaluated first and moves checked; unique result owner required in owning context. Typed resource instruction plan records DB Text calls; compiler includes DB/heap effects and combined runtime only when needed.
- Independent bounded Rust-owned copies passed between runtime locks; no raw Text pointer/SQLite row reference escapes, no lock nesting. Exact read-only one-row/one-column TEXT storage class; max 64 KiB UTF-8 without NUL, no implicit coercion/fallback. Missing row, NULL, BLOB, numeric, multiple rows/columns, invalid UTF-8 and oversize denied. Existing SQLite prepared execution, grants, authorizer, migration, budgets and 4 MiB private store durability unchanged.
- Persistent notes reference: HTTP POST exact owned Text -> bound SQLite value -> unique Text query result -> bounded JSON; separate GET server reopens same private store and reads persisted note. SQL injection text remains data; no public HTTP exposure.

## Prior capabilities
See docs/PROGRESS-alpha12.md and earlier snapshots: LLVM native/Wasm nested by-value types, affine Text/ownership IR and Unicode processing, dedicated native owned Text endpoints, typed Wasm numeric API/DOM and native backend persistent TernDB, bounded HTTP, SQLite/migrations, native bounded tasks, local pkg/fmt/lint/LSP/VSIX. Portable ZIP package and restore scripts validate vendor and modes.

## Still incomplete toward 1.0
- Generic heap collections/affine aggregates and lifetimes, nullable owned payloads and Wasm Text, general whole-program MIR/optimizer, native Windows/macOS/ARM.
- Remote DB, multiwriter/general transactions, general async networking/streaming, TLS/HTTP2/WS, auth/observability, route groups.
- Rich TernUI components/forms/router, SSR/hydration, actual GUI/browser certification.
- Remote registry, transitive solver, complete IDE, signed multiplatform releases, independent security audit and representative 72-hour soak. Full 1.0 not ready.

## Verified alpha.13
151 Rust, 49 owned Text/database/real HTTP durable tests, 68 Text, 48 HTTP owned Text and all earlier regression suites pass. See docs/verification-summary.txt and detailed test logs. Build, fmt, lint, examples, LSP and checksum verified. Next: explicitly bounded Wasm Text owner runtime and DOM text safe APIs to support typed frontend Text transport.
