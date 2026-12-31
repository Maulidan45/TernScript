# Progress log — 0.1.0-alpha.14
Date: 2026-12-29 WIB. Alpha.1–13 remain separate checkpoints.

## Implemented in alpha.14
- WebAssembly supports all existing synchronous native Text operations (new/clone/bytes/chars/equals/append/contains/find/slice/concat/append_text/replace/print/live/drop) through explicit imports; same affine flow, typed resource IR and generated cleanup. Native HTTP, DB, task APIs still denied for Wasm. No Text aggregate or generic numeric API wire expansion.
- Host per-instance monotonic positive i64 BigInt handles, cap 1 MiB each/64 MiB logical UTF-8/1024 live, exact Unicode scalar slicing/find/replace, literal replacement, BOM preservation, bounds/UTF-8/NUL/surrogate checks. No persistent owners across synchronous export boundaries; Text-using instance trap closes instance and clears owners, pending callbacks, signals/listeners/created nodes. Direct forged Wasm test rejects invalid/stale/double release, escaped owner, invalid UTF8 and pointer. No arbitrary JS/DOM pointer enters language.
- New scoped UI text input (single-line max16KiB UTF8), read Text owner, literal textContent display of named owner/loan (max64KiB). Text typed resource IR/ownership and effects include DOM bridge; same explicit root grant and UI component limits. Native/Wasm differential over 3 build profiles, real Wasm simulated DOM event updates, 1500 clean callbacks and error disposal/independent instances.

## Prior capabilities
See docs/PROGRESS-alpha13.md and earlier snapshots: LLVM native/Wasm nested copyable types, native affine Text+owned HTTP/DB persistence, typed Wasm numeric API and DOM, bounded HTTP, SQLite/migrations, native bounded tasks, local pkg/fmt/lint/LSP/VSIX. Reproducible portable checkpoint ZIP/restore with full vendor and modes.

## Still incomplete toward 1.0
- General heap collections/affine aggregates and lifetimes, nullable owned payloads, dedicated Text API wire in Wasm, general whole-program MIR/optimizer, native Windows/macOS/ARM.
- Remote DB, multiwriter/general transactions, general async networking/streaming, TLS/HTTP2/WS, auth/observability, route groups.
- Rich TernUI components/forms/router, SSR/hydration, actual GUI/browser certification.
- Remote registry, transitive solver, complete IDE, signed multiplatform releases, independent security audit and representative 72-hour soak. Full 1.0 not ready.

## Verified alpha.14
151 Rust; 31 new native/Wasm Text differential/negative/UI checks; actual Wasm 1500 event callbacks and independent forged ABI host test. All previous regressions including 49 DB Text, 68 native Text, 48 owned HTTP Text, 22 nested wire, 56 nested, 15 ABI, 101 store, 95 HTTP, 36 other Wasm, 24 async, 5 language files, package and LSP pass. Legacy numeric callback recovery preserved after adding trap disposal for Text. Dist SHA256, standalone UI, offline vendor and release verified. See docs/verification-summary.txt.
