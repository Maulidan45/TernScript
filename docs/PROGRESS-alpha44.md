# Progress log — 0.1.0-alpha.44
Date: 2026-12-29 WIB. Alpha.1–43 remain separate checkpoints.

## Implemented
- PostgreSQL: prepared single-statement integer binding and command count,
  explicit transaction commands, independent write grant, bounded TLS
  transport and strict command/result/error handling. Real local PostgreSQL
  17 tests with restricted database roles (97 assertions). No general SQL
  sandbox or HTTP integration claim.
- MariaDB: optional native standalone scalar integer connector through
  Connector/C 3.4.10, actual MariaDB 11.8.9 TLS service. Requires explicit
  manifest/target grant, loopback IP, separate protected password file,
  configured trusted CA and exact expected leaf certificate. Independently
  verifies the certificate/IP and requires peer fingerprint/native TLS
  verification before queries, restricts results and bounds operations.
  109 actual TLS/result/privilege/deadline assertions. Trusted literal SQL
  and least-privileged server role required. Not a MySQL compatibility
  certification; prepared MariaDB statements and remote hosts remain open.
- Native compiler private temporary workspace cleanup on checked failure and
  normal exit: owner/device/inode, exact newly created directory only, no
  sweep of unrelated files. 41 actual tests. No forced kill/power loss
  recovery claim.
- Storage: compiler 2,435,568 B (+4,168); PostgreSQL app 367,072 B (+4,096);
  MariaDB app 1,194,480 B. Native Hello 14,376 B and SQLite, Redis, hybrid,
  Todo and Wasm sample sizes unchanged from alpha.43; MariaDB driver archive
  optional (12,778,626 B developer file, not bundled into unrelated apps).
  MariaDB server and Connector/C installed separately. Developer toolchain
  system closure measured separately, not implicitly counted as zero.
- Rustfmt, Clippy (warnings denied), 168 Rust tests; complete earlier
  regression suite passed. Actual independent driver checks above.
  89 Cargo SBOM entries; see docs/regression-alpha44.txt.

## Remaining before stable 1.0
Generalized types/heap/MIR, reusable declarative UI/router/hydration,
async/public authorization/quotas, database driver breadth (including
document databases, prepared commands, remote server and HTTP callbacks),
remote registry/signing, native Win/macOS/ARM, remote CI, independent security
audit and a representative 72-hour soak. This is a development checkpoint,
not a production-ready certification.

## Distribution verification
Source and dist both independently passed the 97 PostgreSQL, 109 MariaDB,
and 41 temp cleanup checks. Real Chrome mixed Wasm/SSR 25 assertions;
actual loopback hybrid/Todo transfers remain unchanged at 58,560 and
67,744 B. MariaDB-only optional distribution 4,444,598 B compressed,
16,222,350 B expanded; prebuilt native/Wasm profile and isolation passed
without Rust/Cargo on PATH.
