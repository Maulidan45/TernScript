# Progress log — 0.1.0-alpha.8
Date: 2026-12-29 WIB. Alpha.1–7 remain separate verified checkpoints.

## Implemented in alpha.8
- Real TernDB persistence in a single operator-authorized private directory. Exact logical store literal and matching root manifest permission, separate operator name/directory grants. Linux anchored no-follow directory traversal; regular owned 0600 single-link snapshot/lock, 0700 directory, nonblocking exclusive lock. Reject unsafe names, paths, links/nonregular files, size/checksum and schema integrity problems.
- SQLite remains in memory; 4MiB bounded image, fixed deserialize allocation on reopen, defensive settings, foreign keys, instruction/time budgets and query limits. Writes publish SHA-256 envelope via exclusive temp file, file sync, atomic directory-relative rename (no replace on first save), directory sync. Snapshot identity checked. No journal/WAL/SQLite app filesystem path. Same-UID threat excluded, checksum not authentication, power-loss certification pending; sync failure after rename may be ambiguous, no successful response reported.
- Transactional consecutive literal migrations with protected metadata and exact SQL SHA-256. Return 1 applied/0 exact replay; checksum mismatch/gap/failure denied and prior snapshot retained. SQL migration cannot control transaction or reserved metadata; normal persistent DDL denied. Prepared two-Int bind/query and version() added. One store per process, no app multistatement transactions except migrations.
- Real full-stack example persistent_counter: compiler-verified POST changes an SQLite-backed counter, generated schema and Node client. Actual values 5,12,10 across three native process runs and two restarts; migration replays idempotently.
- Manifest, effects (database.store/name list), module imports, LSP, package grant restrictions updated. Additional security tests cover no-grant/wrong grant, checksum drift/tamper, rollback, bounded image size, symlink/hardlink/FIFO, unsafe permissions, locking and restart.

## Prior capabilities
See docs/PROGRESS-alpha7.md and docs/PROGRESS-alpha6.md: typed JSON GET/POST and schema client, bounded HTTP/1.1 loopback, scalar and fixed aggregate LLVM native/Wasm compiler, tagged sums, affine stack/heap Text, resource IR/effects, bounded coroutine tasks/channels, simulated reactive Wasm UI, local package manager, fmt/lint/LSP/VSIX.

## Still incomplete toward 1.0
- General nested/generic aggregates, lifetimes, whole-program MIR, optimization, borrowed/dynamic request strings, native Windows/macOS/ARM.
- Generalized transactions, remote PostgreSQL, migration rollback tooling, encryption, concurrent writers, async networking/TLS/HTTP2/WS, route groups, auth and observability.
- Integrated Wasm frontend API fetching, declarative components, forms/routing, SSR/hydration, real browser verification. Client host currently tested in Node.
- Remote registry/transitive solver, full IDE, reproducible signed cross-platform artifacts, comprehensive independent security review and 72-hour representative soak. Full 1.0 production gate remains open.
Next: integrated TernUI/Wasm fetch and reference frontend+backend+DB app with declared contracts and host allowlists. 

## Verified alpha.8 results
148 Rust tests, 101 persistent store checks, actual native persistent POST client (5→12→10 over two restarts), 95 HTTP/JSON, 47 Text, 36 native/Wasm differential, 24 async and 4 language tests passed. Rustfmt/Clippy, vendored offline release, package/lock/archives, LSP, existing SQLite/HTTP/client/Wasm simulated DOM regressions passed. 66-component unsigned Cargo SBOM, local VSIX 0.1.8 ZIP/XML/JS syntax and dist checksum verification. Short local API 800/800, 8 clients, 2274.49 req/s p95 5.524ms, no TLS/DB; native Hello 14,376B p95 1.193ms, C same bytes p95 1.025ms, Wasm 163B excluding bridge. No claim of broad superiority or production readiness.
