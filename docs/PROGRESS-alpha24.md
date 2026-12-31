# Progress log — 0.1.0-alpha.24
Date: 2026-12-29 WIB. Alpha.1–23 remain separate checkpoints.

## Implemented
- Generalized scalar List/loan compiler types, distinct List<Int>, List<Float>, List<Bool>. Explicit list/floats/bools constructors, typed clone/move/borrow/consuming parameters and returns, native/Wasm indexed reads and writes, Option lookup/pop, exact element types. General user-defined generic types and nested heap aggregates still unavailable.
- Shared native and Wasm tagged i64 word arenas: kind 0/1/2, Float bits through LLVM bitcast, Bool validated 0/1, kind checked for every operation/drop. Old Int-only ABI forwards kind 0; negative IDs and zero cleanup semantics unchanged. 8 bytes/element shared capacity and live quotas, including Bool. Existing typed Text/DB/UI safety unchanged.
- See docs/PROGRESS-alpha23.md for prior features and test scope.

## Stable-release blockers
Broader collections, heap/lifetimes/MIR, real native Windows/macOS/ARM and supported browser, generalized async/public networking/identity/CPU limits and advanced UI/SSR/hydration, remote DB/registry/signed artifacts/remote CI, independent audit and 72h representative soak. Full 1.0 not ready.

During regression the 64MiB reserved-capacity pop-retains test once exceeded its 45s Node process timeout. Exact isolated reproduction returned the expected TERN-R0502 in 0.474s. The full suite was restarted; this was an observed transient timeout, not counted as a pass until the repeat completes.

## Verified alpha.24
- Rustfmt/Clippy warnings denied,153 Rust tests and offline release passed. 67 typed native/Wasm checks: Float signed zero/NaN and exact binary64, Bool false/true, typed Option, copy/move/loans/mutation/cleanup, cross-kind compile rejection, shared live/capacity quotas, direct native ABI exact raw Float bits/invalid Bool and wrong-kind rejection. 21 forged typed Wasm ABI tests passed (including exact NaN payload, signed zero, typed kind mismatch, old Int wrapper rejection, invalid Bool words, stale handle, trap disposal). Actual native typed List -> HTTP -> compiled Wasm Option<Float>/Option<Bool> Some(5.5), Some(false), None and owner cleanup passed.
- Full regression retry passed; earlier isolated 45s capacity case timeout reproduced correctly and repeat suite passed 102 prior List,33 old forged Wasm ABI,75 concise list, actual Option<Int> HTTP/Wasm, 1500 compiled List UI simulated DOM and pending abort. 156 transport,55 TLS,95 auth,62 txn,52 routes,18 Text API,31 WasmText+1500 events,49 DBText,68 Text,48 HTTPText,22 nested wire,56 nested,15 numeric API,101 store,95 HTTP,36 other Wasm,24 tasks,5 language, full-stack/DB/contracts/package/LSP all passed. 86 unsigned SBOM components, VSIX and dist checksum verified.
- Typed example338312B native /740B Wasm (host excluded), both print 5.5,true,No price. Int list microbench 100000 push/read+sum/clear native338312B median3.592ms p95 8.607ms incl startup reported child RSS12416KiB; Wasm503B median27.929ms p95 36.074ms app.run only, excludes host/compile/instantiate/startup. 30 samples, not comparable end-to-end. Hello14376B p95 1.325ms vs C14376B p95 1.183ms, Wasm164B; plain local HTTP800/800 2044.67 req/s p95 7.283ms,973304B no TLS/DB. No general speed or production claim.
- Next unify full-stack local developer workflow (ternscript dev), then continue broader features and release gates.
