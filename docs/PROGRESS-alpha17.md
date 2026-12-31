# Progress log — 0.1.0-alpha.17
Date: 2026-12-29 WIB. Alpha.1–16 remain separate checkpoints.

## Implemented in alpha.17
- Native db.transaction([Int[,Int]], local callback fn(...)->Int): explicit idle opened persistent store, argument types and callback checked. Static generated adapter with fixed copied integer ABI. Compiler tracks database.transaction/admin effects, rejects transitive nested transaction, store open/migrate, network/UI/API/task/async, synchronous loops and recursive call chains. Version read and normal synchronous query/bind including owned Text allowed.
- Runtime begins normal application transaction using INTERNAL begin, releases DB lock before calling trusted synchronous adapter, tracks owner thread, start time and operation count; verifies active transaction state on each call and return. Up to 256 DB operations, 5 sec elapsed checks and existing statement limits. Suppress snapshot publication inside transaction only; status0 commits and persists once, any nonzero rolls back unchanged and returns status. User SQL transaction control and protected metadata remain denied. Fatal SQL/error terminates process, previous snapshot unchanged before commit; not request-isolated and no rollback of other effects.
- Real ledger multi-update and Unicode Text audit example, POST typed HTTP transaction and GET balances; exact rollback/hash, commit, read-your-writes, reopen, runtime grants, invalid effects and operation budget tests.

## Prior capabilities
See docs/PROGRESS-alpha16.md and prior milestones: LLVM native/Wasm nested value types, affine Text native/Wasm and DOM, native typed HTTP and SQLite Text persistence, dedicated frontend Text API, multi-route static mixed numeric/Text listener, bounded tasks, local package/fmt/lint/LSP/VSIX, portable verified ZIP and restore.

## Still incomplete toward 1.0
- General affine heap collections/lifetimes, nullable owned payloads, whole-program MIR/optimizer, native Windows/macOS/ARM.
- General transaction error handling/loops, remote and multiwriter DB, generalized async networking, TLS/HTTP2/WS, authentication/observability/middleware and handler CPU preemption.
- Rich TernUI components/forms/router, SSR/hydration, actual browser GUI certification.
- Remote registry, transitive solver, complete IDE, signed multiplatform releases, external security audit and representative 72-hour soak. Full 1.0 not ready.

## Verified alpha.17
153 Rust tests plus 62 atomic persistent transaction checks: commits/rollbacks, snapshot hash preservation, SQL/constraint/operation failures, effects/recursion/loop denial, durable actual HTTP transfer/read. All alpha.16 and earlier regression suites, fmt, Clippy, release, package/LSP, examples, SBOM and dist checksums passed. See docs/verification-summary.txt. Next: explicit authenticated native listener and operator-secret handling, denial-before-dispatch and safe diagnostics.
