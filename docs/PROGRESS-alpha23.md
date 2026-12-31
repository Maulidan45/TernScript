# Progress log — 0.1.0-alpha.23
Date: 2026-12-29 WIB. Alpha.1–22 remain separate checkpoints.

## Implemented
- Concise variadic List<Int> initial values 0..1024, all evaluated left-to-right before allocation. Named owner/loan len and indexing, mutable index assignment with index checked before RHS, static owner recheck afterward.
- Safe try_get and try_pop yield Option<Int> on invalid index/empty; actual LLVM branch and zero-inactive Option tag/payload, checked existing i64 ABI. Native/Wasm parity without additional host imports. Wrong owner/handle remains invalid. Fixed copyable array/record behavior unchanged.
- Prior actual Wasm UI and list resource disposal preserved. Full prior features in docs/PROGRESS-alpha22.md.

## Stable-release blockers
Other collection element types, generalized heap/lifetimes/MIR, real supported browser and native Windows/macOS/ARM, public identity/rate limits/CPU sandbox, general async, rich UI/SSR/hydration, remote DB/registry/signing, genuine remote CI, independent audit and 72h representative soak. Full 1.0 not ready.

## Verification alpha.23
- Rustfmt/Clippy -D warnings,153 Rust tests and offline release PASS. 75 concise native/Wasm tests: constructor source order/zero/allocation cap, signed64 extrema, direct indexing/len, mutable and immutable loans, Option Some/None, empty/negative/maximum and bounds-before-RHS trap, stale owner through scalar operand, 1500-loop cleanup, arrays unchanged, randomized operations, context resource plan. Actual compiled native HTTP List lookup -> typed Option<Int> -> actual Wasm match (Some(7), None), server owner cleanup, repeated PASS.
- 102 prior native/Wasm List and 33 forged ABI checks, compiled List UI updated to concise syntax then 1500 simulated DOM events, exact i64, pending API abort/late response suppression PASS. All prior 156 workers,55 TLS,95 auth,62 transactions,52 routes,18 Text API,31 WasmText+1500 UI,49 DBText,68 Text,48 HTTPText,22 nestedWire,56 nested,15 numericABI,101 store,95 HTTP,36 other Wasm,24 async,5 language, actual full-stack/DB/contract/package/LSP regression PASS. 86 unsigned SBOM components, VSIX and all dist checksums.
- Concise native example338312B / Wasm624B (host excluded), both output 3,42,No value,9; list UI831B Wasm / standalone34243B actual embedded host. 100000 pushes/reads + checked sum/clear: native338312B median3.146ms p95 4.329ms (includes process startup; reported child RSS12160KiB); Wasm448B median24.388ms p95 29.748ms (app.run only excludes compile/instantiate/Node startup). 30 samples each, no direct comparable end-to-end speed claim. Native Hello14376B p95 1.296ms vs C14376B p95 1.519ms; Wasm164B host excluded, local plaintext HTTP800/800 2450.13req/s p95 5.426ms,973304B, no TLS/DB. No production performance claim.
- Next extend scalar list element types Float/Bool with checked ABI and exact native/Wasm semantics; master conformance and all release blockers remain.
