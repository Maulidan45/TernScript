# Progress log — 0.1.0-alpha.25
Date: 2026-12-29 WIB. Alpha.1–24 remain separate checkpoints.

## Implemented
- Actual unified full-stack local command ternscript dev [PROJECT] [--port PORT] for server.tern + ui/main.tern and explicit manifests. Private temporary compilation and bounded fixed asset snapshot, generated contracts equality, existing capability grants, trusted embedded host/client/runner. No source writes. Node required only for development, generated native application unchanged.
- Strict loopback proxy exact Host/origin and typed method/prefix/id, no TLS/bearer exposing operator credentials, direct HTTP local upstream no redirects/environment proxy/credential forwarding, CSP, bounded header/body/response/connections and deadlines. Backend/proxy startup and owned process supervision, parent death/signal cleanup, normal final response drain. No production or arbitrary public server.
- See docs/PROGRESS-alpha24.md for prior language/runtime features.

## Stable-release blockers
Complete general collections/lifetimes/MIR, native Windows/macOS/ARM and actual supported browser, rich UI/SSR, general async/public production networking and service auth/rate limits/CPU quotas, remote DB/registry/signed artifacts, real remote CI/independent audit and 72-hour representative soak remain. Full 1.0 not ready.

Dev proxy regression hardening: direct socket upstream instead of environment-sensitive fetch, file no-follow/nonblocking final read with inode verification, reject browser cross-site/same-site fetch metadata on GET as well as POST origin check.

## Verification alpha.25
- 153 Rust tests, Rustfmt/Clippy -D warnings and offline release passed. 51 unified dev checks twice on final compiler: actual build of native backend and compiled Wasm served from private loopback proxy, persistent Unicode notes save, GET/restart and owner cleanup, exact assets/contract/CSP/Host/Origin/fetch metadata, no source exposure/writes, malformed framing, absolute header/body deadlines, cross-origin and symlink/oversize/TLS-auth/stale-contract/permission denial, proxy collision and owned process cleanup, normal backend cap final response drained. Node proxy env configured to unreachable loopback proxy; direct backend socket still succeeded. Actual Wasm/Node simulated DOM, not real browser GUI. Initial regression started during runner rebuild and saw old binary lacking new fetch metadata check; final build and full rerun passed.
- All prior 156 workers,55 TLS,95 auth,62 transactions,52 routes,18 Text API plus forged host,31 Wasm Text+1500 events,49 DBText,68 Text,48 HTTPText,22 nested wire,56 nested,15 numeric ABI,101 store,95 HTTP,36 other Wasm,24 tasks,5 language,102 List+33 forged+75 ergonomic+67 typed+21 typed forged+1500 actual Wasm List UI, actual Option<Int/Float/Bool> HTTP/Wasm, DB/full-stack/contract/package/LSP regressions passed. 86 unsigned SBOM components, VSIX and full dist checksums.
- Compiler binary2136488B with embedded local dev runner/host/client; generated basic hello14376B unchanged. Local microbench Hello p95 2.115ms vs C14376B p95 1.712ms, Wasm164B host excluded. Legacy local HTTP800/800,8 clients,2164.55req/s p95 6.008ms,973304B no TLS/DB. No production speed claim. Next bounded native HTTP admission and application work budgets, remaining release gates.

Bundled dist compiler and runtime archives independently passed all 51 dev checks again (docs/dev-dist-test-results.txt), including compiled Wasm note save/reopen and process cleanup.
