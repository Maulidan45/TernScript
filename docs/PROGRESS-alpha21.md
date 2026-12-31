# Progress log — 0.1.0-alpha.21
Date: 2026-12-29 WIB. Alpha.1–20 remain separate checkpoints.

## Implemented
- Actual dynamic native List<Int>, distinct type and lexical loan domain, named collection operations, explicit move/clone/consuming argument and returning owner, lexical cleanup with early exits/replacement.
- Native Vec<i64> separate registry with negative never reused opaque IDs (positive Text, zero moved). Capacity quotas: 131072 elements/list, 1024 live, 8388608 reserved elements total. Checked index, empty pop trap, fallible geometric reserve; clear frees capacity, pop retains. No total RSS claim.
- Typed collection resource instructions and LLVM ABI, compiler type/effect checks, memory.list, lint/LSP/syntax highlighting. Wasm check/build rejects List<Int> while host implementation pending. Only Int payload; no owned lists in aggregate/JSON/async.
- Prior capabilities and limits documented in docs/PROGRESS-alpha20.md.

## Stable-release blockers
Wasm list parity and general heap aggregates/lifetimes, full MIR, native Windows/macOS/ARM/browser verification, generalized async networking, public-service identity/rate limits and CPU budgets, advanced UI/SSR/hydration, remote DB, package registry/signing, independent security audit and 72-hour representative soak. Full 1.0 not ready.

Regression discovery: TLS 401 with a separately written error body could truncate on a peer that had already sent an unauthorized POST body (TCP reset on close without draining). Pre-dispatch framing/auth errors now send header-only Content-Length: 0, preserving error status and challenge without draining unauthorized data. Strengthened old TLS/auth/worker tests to require full empty-body error response, and re-run all regressions.

## Verification alpha.21
153 Rust tests, 54 native dynamic List<Int> checks (including actual ABI forged/cross-kind/stale, capacity/live quotas, early returns and 1500-loop cleanup, deterministic randomized vector, module and lint), Rustfmt/Clippy warnings denied, offline release. 156 parallel transport, 55 TLS, 95 auth (increased empty-body denial assertions), 62 transactions, 52 routes, 18 Text API, 31 Wasm Text+1500 UI, 49 DBText, 68 native Text, 48 HTTPText, 22 nested wire, 56 nested, 15 numeric ABI, 101 store, 95 HTTP, 36 other Wasm, 24 async, 5 language and all full-stack/DB/contract/package/LSP regressions passed. 86 unsigned SBOM components and regenerated dist/VSIX checksums.
Actual list microbench: native size-profile executable338312B, 100000 pushes and indexed reads plus verified sum/clear, 30 warm launches, median3.729ms p95 6.263ms, reported child RSS12416KiB including process startup. No general speed/total memory claim. Hello14376B p95 1.207ms vs C14376B p95 1.381ms, Wasm164B excludes host. Legacy loopback HTTP 800/800 at1808.04req/s p95 7.709ms,973304B, no TLS or DB. Native List sample outputs 42,100,11. Master-scope matrix docs/conformance-matrix.md. Next Wasm List parity with resource cleanup and exact i64, then additional collection types and broader language/frontend features.
