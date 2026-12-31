# Progress log — 0.1.0-alpha.11
Date: 2026-12-29 WIB. Alpha.1–10 remain separate verified checkpoints.

## Implemented in alpha.11
- Backend typed POST accepts bounded recursive copyable records, Array, Option/Result with Int/Float/Bool leaves. Wasm API request/response now accepts same recursive numeric types; native static String JSON response unchanged, incoming/Wasm String and owned payloads deliberately rejected.
- Deterministic flattened i64 wire: scalar bit word, record declaration order, array index order, Option tag+payload, Result tag+ok+err, inactive words zero. Compiler LLVM adapters reconstruct and pack typed SSA without application pointers. Max 8192 words and prior layout/metadata/frame budgets. Wasm embedded metadata v2 carries word counts, root grant exact schema and host independently derives layout, rejects mismatch, validates bounds and inactive zeros; completion token and async cancellation/deadline safeguards preserved.
- Strict native recursive serde visitor rejects duplicate object fields at every level including escaped-equal keys, caps depth/nodes/fields/elements; exact record/array/variant validation, native i64 lexical/range and finite Float. Legacy static JSON response guard also strict. JS contract client uses strict JSON parse with raw numeric lexemes, unique keys, well-formed Unicode and exact schema decode, rejects unsafe/rounded/fractional-exponent Int values before callback. Full native i64 supported; JS number data restricted to safe integers.
- Actual nested POST example and compiled Wasm callback client, two live requests, both variant tags, zero-length arrays, mixed Int/Float/Bool, nested duplicate/shape/overflow/finite negatives, strict JS parsing and tampered word count refusal. Existing reference persistent app maintained.

## Prior capabilities
See docs/PROGRESS-alpha10.md and earlier snapshots: LLVM native/Wasm nested by-value types, affine Text/ownership IR, typed full-stack Wasm API/DOM simulation/live native backend and persistent TernDB, bounded HTTP, SQLite/migrations, native bounded tasks, local pkg/fmt/lint/LSP/VSIX.

## Still incomplete toward 1.0
- Generic recursive heap types and lifetimes, owned incoming/Wasm String/Text data, general whole-program MIR/optimizer, native Windows/macOS/ARM.
- Remote DB, multiwriter/general transactions, general async networking, streaming, TLS/HTTP2/WS, auth/observability, route groups.
- Rich TernUI components/forms/router, SSR/hydration, actual GUI/browser certification.
- Remote registry, transitive solver, complete IDE, signed multiplatform releases, independent security audit and representative 72-hour soak. Full 1.0 not ready.

Next: owned dynamic request/response text or richer native/frontend string handling, with explicit proven lifetimes and resource limits. Then further production hardening.

## Verified alpha.11
151 Rust tests, 22 native recursive POST/shape/wire checks including legacy duplicate-output rejection and actual nested Wasm/Node client ABI + strict parser negative checks. Included compiled native/Wasm example executed and verified. 56 nested aggregate native/Wasm, 15 frontend ABI, actual persistent frontend regression, 101 store, 95 HTTP JSON, 47 Text, 36 earlier native/Wasm, 24 async, 5 TernScript language files passed. All package/LSP/DB/contract-client/UI regressions, Rustfmt/Clippy and offline build passed. Dist checksums verified, 66-component unsigned Cargo SBOM and VSIX 0.1.11. Brief local 800/800 API benchmark 2706.13 RPS/p95 4.334ms (8 clients, no TLS/DB); Hello native 14376 bytes p95 1.070ms, C same size p95 3.241ms, Wasm164 bytes excluding host. No broad performance claim.
