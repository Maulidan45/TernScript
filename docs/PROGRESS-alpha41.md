# Progress log — 0.1.0-alpha.41
Date: 2026-12-29 WIB. Alpha.1–40 remain separate checkpoints.

## Implemented
- First actual TernDB PostgreSQL connector: explicit literal profile, independent manifest and operator grant, system libpq v5 loaded only when selected, one synchronous native connection on original thread, verify-full localhost TLS with anchored private password and CA files. No ambient PG* connection overrides. Extended protocol one statement, one optional bound signed Int, strict exactly one non-null integer cell. Generic fail-stop errors, no exposure of server error text or password; 3-second absolute polling deadlines, server statement/lock timeouts.
- Initial scope is standalone native synchronous scalar queries; compile-time denies Wasm and combinations with HTTP, tasks, UI and SQLite. No write API, row collections, pooling, remote hosts or NoSQL yet. Trusted SQL and least-privilege PostgreSQL role required; not a SQL sandbox or hard RSS/CPU bound.
- Reference PostgreSQL code and operator quickstart in examples/postgres. Rootless actual PostgreSQL 17.12 test server constructed only in temporary files, SCRAM/TLS, restricted non-superuser used against synthetic values.
- Storage acceptance criteria: measure developer footprint, actual compiled/server closure and browser assets independently. Alpha.40 byte baseline plus repeatable size script, small and larger hybrid/Todo examples. No promise for arbitrary media/data volume, no production transfer/caching or clean-install certification. Existing SQLite app size change measured; no extra libpq DT_NEEDED.
- All earlier language, HTTP, SSR/SSG, Wasm, SQLite, and developer tools retained.

## Verification
- Rustfmt, Clippy -D warnings, offline locked release and 165 Rust tests passed.
- 70 actual PostgreSQL checks: TLS status, integer boundaries/OIDs, one bound parameter, singleton result, no null/text/multi-row/multi-column/multi-statement, invalid SQL, timeout, wrong password/CA/hostname/grant/port/profile and ambient PG* denial, links and unsafe permissions, independent manifest and target restrictions, actual generated binary, libpq not eagerly linked. Generated native PG example 362,976 bytes.
- SQLite comparison in same size build: 2,376,240 bytes alpha.40 → 2,380,400 bytes alpha.41 (+4,160 bytes, ~0.175%). No libpq eager linkage. A separately operator-installed PostgreSQL/libpq is required to use connector.

## Stable-release blockers
Generalized heap/types/lifetime/MIR, standard-library breadth, actual native Windows/macOS/ARM, broader browser/mobile, generalized SSR/hydration/router, async/public networking/multiuser authorization/quotas/CPU isolation, remote SQL/NoSQL and registry/signing, remote CI/independent security audit and representative 72-hour soak. Stable 1.0 not ready.

Actual browser storage/transfer baseline (Chrome headless, new page then
reload of same developer endpoint):
- Hybrid SSR/Wasm notes: 7 requests, 55,481 encoded body bytes and 57,581
  transfer bytes on each visit.
- Todo CRUD dashboard: 8 requests, 64,365 encoded body bytes and 66,765
  transfer bytes on each visit.
- Dev intentionally serves no-store and no compression; no cached or
  compressed production claim. Actual numbers in docs/browser-size-alpha41.json.

Prebuilt developer test: verified official Debian lld-19 rootlessly
(standalone wasm-ld shares system libLLVM19). With only /usr/bin:/bin on
PATH, no rustc/Cargo, tested native hello, Wasm hello, SQLite and PostgreSQL
builds. Compiler 2,415,016 B + standalone Wasm linker 5,634,096 B;
optional DB archive 10,518,412 B. Both use one existing system LLVM, no
duplicate Rust LLVM dependency. Existing system libraries and C tools
are additional; this is not clean OS installation size. Actual measurement
docs/developer-size-alpha41.json.

Full prior regression suite passed; packaged compiler plus updated static
archives independently reran all 70 PostgreSQL checks and 25 actual
sandbox-enabled Chrome hybrid assertions. Measured hybrid and Todo backend
binaries unchanged at 3,941,040 B; their Wasm binaries unchanged (2,227 B
and 8,530 B). Whole static asset bodies 55,477 B and 64,296 B,
gzip size estimates 17,790 B and 19,927 B respectively; dev runtime
actual transfer is uncompressed. Selected prebuilt native app and shared
system files have separate budgets. Compiler and standalone linker
shared library closure 166,885,336 bytes (already installed on this test
machine; additional if not installed); C toolchain not included.
