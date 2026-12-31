# Progress log — 0.1.0-alpha.22
Date: 2026-12-29 WIB. Alpha.1–21 remain separate checkpoints.

## Implemented
- Native/Wasm parity for real bounded affine dynamic List<Int>. Compiler emits typed i64 calls; explicit Wasm linker and host import allowlists; JS list arena distinct from positive Text IDs, negative BigInt handles, BigInt64Array capacity, checked signed64 operands/index and arity, preallocation quotas, clone/clear/pop semantics match native.
- Shared heap invocation lifecycle: owner escape and heap-using trap dispose instance, clears both registries, listens/DOM and pending API cancellations, suppress late completion. Per-instance lists never cross invocation. No generalized app CPU sandbox or total RSS guarantee.
- Real compiled list UI reads signed64 extremes with independent local ownership. Native list implementation remains unchanged. Prior alpha21 features and bounds in docs/PROGRESS-alpha21.md.

## Stable-release blockers
Generic element types and heap aggregates/lifetimes, full MIR, native Windows/macOS/ARM, actual browser, generalized async networking and public service identity/rate limits/CPU budgets, advanced UI/SSR/hydration, remote DB/registry/signing, remote CI, independent audit and 72-hour representative soak. Full 1.0 not ready (master matrix docs/conformance-matrix.md).

## Verification alpha.22
- 153 Rust tests, Rustfmt/Clippy -D warnings and offline release passed. 102 native/Wasm List<Int> tests: exact signed64 extrema across 3 profiles, ownership/loans/early return/loop cleanup, randomized native/Wasm vector oracle, both-target bounds and negative compilation, max list/live/aggregate capacity, pop retains budget and clear releases it, cross-kind native ABI and modules/lint/effects. 33 forged Wasm ABI checks wrong argument type/arity, wrong new-result conversion/escape, stale/non-live/cross-kind/double-drop, zero sentinel, bounds and disposal.
- Actual compiled Wasm UI: 1500 event invocations, exact signed64 display and short-lived owners, grant denial, instance independence, trap disposal, pending API abort and late response suppression; List cannot be typed callback payload. Actual Wasm + Node simulated DOM, not genuine GUI browser certification. List UI Wasm820B (excludes host); standalone HTML34231B includes exact host and Wasm, no external assets.
- All prior 156 transport workers,55 TLS,95 auth,62 transaction,52 routes,18 Text API + forged host,31 Wasm Text+1500 UI,49 DBText,68 native Text,48 HTTPText,22 nested wire,56 nested,15 numeric ABI,101 store,95 HTTP,36 other Wasm,24 tasks,5 language, DB/full-stack/contract/package/LSP regression passed; 86 unsigned SBOM components, VSIX and all dist checksums verified.
- Actual local microbench 100000 push/get plus checked sum/clear: native size338312B median3.630ms p95 5.795ms (30 warm launches, includes process startup, reported child RSS12416KiB); Wasm448B (excludes host), median24.429ms p95 27.512ms (30 Node app.run only, excludes startup/compile/instantiate/dispose). No direct comparable overall runtime claim. Hello14376B p95 1.513ms vs C14376B p95 1.177ms, Wasm164B excludes host. Legacy local plaintext HTTP800/800 2367.8 req/s p95 5.152ms,973304B, no TLS/DB. No general production/load claim.
- Next concise collection syntax and safe Option-valued lookup/pop, then broaden generic collection and frontend support.
