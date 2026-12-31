# Progress log — 0.1.0-alpha.45
Date: 2026-12-29 WIB. Alpha.1–44 remain separate checkpoints.

## Implemented
- MariaDB: `maria_query_int(sql, value)` binds Int via the real server
  prepared protocol; zero-parameter scalar query now uses the same
  protocol. `maria_exec` and `maria_bind_int` return affected counts and
  support explicit transactions. Independent compile-time write grant,
  runtime profile grant, least-privileged roles, param and shape checks
  before execution (a scalar query cannot perform a normal DELETE).
  Exact C ABI probe of MYSQL_BIND and MYSQL_FIELD; preserved TLS CA/IP/
  live leaf pin, 3-second total nonblocking polling deadline and no
  auto-retry. 191 actual MariaDB 11.8.9 TLS/command/query/grant/transaction
  integration checks passed. Trusted SQL/role required; not a SQL sandbox.
- MongoDB official signed server 7.0.50 and C driver 1.30.4 real TLS+SCRAM
  feasibility succeeded: BSON Int64 min value, reader/writer privileges,
  wrong CA/password and unauthenticated read denied. Reproducible C
  reference fixture in tests/; no TernScript MongoDB connector yet.
  8.0.40 startup blocked by tcmalloc CPU topology assertion in this
  environment, no claim of 8.x interoperability. See
  docs/mongodb-feasibility-alpha45.txt for packages and exact digests.
- 168 actual Rust tests, rustfmt and Clippy warnings denied and pinned
  offline release. Full regression and distribution checks recorded
  separately.

## Remaining before stable 1.0
Generalized types/heap/MIR, reusable declarative UI/router/hydration,
async/public authorization/quotas, database driver breadth (MongoDB,
Firebase, remote TLS, HTTP integration, generalized results and binding),
remote registry/signing, native Win/macOS/ARM, remote CI, independent
security audit and a representative 72-hour soak. Development checkpoint,
not production-ready certification.

## Verified distribution and storage
- Full prior regression passed (initial prepared driver 178 checks);
  strengthened final SELECT-only guard, actual write example and revised
  runtime independently retested source and dist: 191 MariaDB checks
  each. 97 PostgreSQL, 119 Redis, 41 temp cleanup, 25 real Chrome mixed
  Wasm/SSR assertions, 89 SBOM components, VSIX and dist checksums.
- Compiler 2,439,664 B (+4,096); MariaDB read and write sample each
  1,194,480 B (read sample unchanged), SQLite/PostgreSQL/Redis, native
  and Wasm reference web apps and Hello/Tailwind sizes unchanged.
  MariaDB developer library 12,786,328 B optional, not part of unrelated
  binaries. Browser loopback transfer hybrid 58,560 B and Todo 67,744 B.
  Existing system LLVM/C/linker and DB software separate.
- MariaDB optional profile: 4,447,436 B ZIP (16,234,148 expanded, 180
  files) verified prebuilt native and Wasm without Rust/Cargo on PATH,
  optional runtime isolation. No claims of clean OS/toolchain totals.
