# Progress log — 0.1.0-alpha.26
Date: 2026-12-29 WIB. Alpha.1–25 remain separate checkpoints.

## Implemented
- Optional listener-wide admission rate, canonical operator environment configuration, monotonic integer fractional token bucket, shared across all transport workers. Authentication/framing failures are excluded; health, unknown routes and other framed authenticated requests count. 429 empty response and fixed Retry-After: 1; denied dispatch never invokes an application handler.
- Optional synchronous handler fuel, native LLVM-generated function/statement/loop charges, scoped thread-local counter on original dispatch thread. Reset per request; outside dispatch or unset is a no-op. Exhaustion exits process 76 with fixed diagnostic, not recoverable request timeout. Empty loops and recursion charge. No CPU-time, stack, memory or rollback guarantee.
- Prior one-command full-stack dev and all previous subsets remain (docs/PROGRESS-alpha25.md).

## Stable-release blockers
Complete general collections/lifetimes/MIR, native Windows/macOS/ARM and actual supported browser, rich UI/SSR, general async/public production networking and identity-aware quotas/CPU isolation, remote DB/registry/signed artifacts, real remote CI/independent audit and 72-hour representative soak remain. Full 1.0 not ready.

## Verification alpha.26
- 159 Rust tests, Rustfmt/Clippy -D warnings and offline release PASS.
- 111 actual HTTP admission/work-budget checks: serial and 4-worker listener, authenticated plaintext and TLS, invalid config before bind, malformed/unauthorized requests not charged, exact burst/refill and concurrent shared quota, refusal before durable DB mutation, accepted connection cap and metadata logs, normal exact fuel/reset per request, empty while/range/foreach and recursion terminate with exit76. Deterministic fractional bucket/limit/scope unit tests included above.
- All prior regression suites pass: 156 workers, 55 TLS, 95 auth, 62 transactions, 52 routes, 18 Text API plus forged host, 31 Wasm Text and 1500 UI invocations, 49 DBText, 68 Text, 48 HTTPText, 22 nested wire, 56 nested, 15 numeric ABI, 101 store, 95 HTTP, 36 Wasm, 24 tasks, 5 language, 102 List+33 forged+75 ergonomic+67 typed+21 typed forged+1500 actual List UI, actual Option<Int/Float/Bool> HTTP/Wasm, 51 unified dev, DB/full-stack/contract/package/LSP. VSIX, 86 unsigned SBOM components and dist SHA256 verified. Bundled dist passed the same focused 111 checks independently.
- Native Hello 14376B, p95 1.777ms vs C 14376B p95 1.663ms; Wasm164B host excluded. Compiler 2136488B. Legacy unprotected loopback HTTP microbenchmark 800/800, 8 local clients: 1558.91 req/s p95 10.044ms; repeat 1878.21 req/s p95 7.581ms, API977400B. Prior checkpoint measured 2164.55 req/s, so this run does not establish a speedup; transient environment and instrumentation overhead not isolated. No general production performance claim.
