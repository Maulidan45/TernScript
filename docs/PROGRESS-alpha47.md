# Progress log — 0.1.0-alpha.47
Date: 2026-12-29 WIB. Alpha.1–46 remain separate checkpoints.

## Implemented
- Optional actual native Firestore **local emulator only** connector:
  `firestore_open`, `firestore_get_int`, `firestore_exists`,
  `firestore_insert_int`. Official emulator 1.19.8 on Java 21 verified
  with real REST, separate project and write manifest/runtime grants,
  demo-* project IDs only, fixed numeric loopback HTTP with no live
  fallback. A special emulator-only owner authorization header is admin
  bypass; not a production credential or Rules-based user authorization.
  Open validates config and starts transport, I/O on first operation.
- Strict canonical signed64 string integerValue, exact resource and
  document schema plus bounded timestamp shape; malformed, oversized,
  duplicate field, wrong or missing value rejected as appropriate.
  New insert only; duplicate never replaces; no implicit retries.
  Libcurl 8.14.1 pinned official C ABI, no redirects/proxy/netrc, 1-second
  connect/3-second total transfer budgets, 8 KiB body/16 KiB header caps;
  generic failures, no server errors or credentials logged. 168 actual
  source checks passed (real emulator and independent forged local HTTP
  response, chunked cap and stall, denied ordinary unauthenticated
  requests, proxy/ambient production config ignored).
- Native application 412,144 B, optional lazy curl runtime. Actual
  installed curl shared closure 22,505,640 B (33 files incl system
  libraries; libcurl itself 983,720 B). Java/emulator jar 63,634,791 B
  separately installed and not bundled. No clean OS storage claim.
- Production Firebase not tested or implemented in this checkpoint.
  Official Firestore documentation distinguishes Firebase Authentication
  ID token authorization under Rules versus service-account OAuth IAM;
  backend IAM usage needs explicit app-user authorization. Emulator
  differences include compound indexes, limits and transaction behavior.
  Next checkpoint: separate HTTPS/auth mode, no emulator failover;
  live integration requires authorized test project.
- 169 Rust tests, rustfmt and Clippy warnings denied, pinned offline
  build. Full prior regression/distribution checks remain separate.

## Remaining before stable 1.0
Production Firebase HTTPS/token validation and authorized live tests,
broader write/query/data types, TernDB HTTP integration/remote, generalized
types/heap/MIR, fuller reusable UI/router/hydration, async/public backend
auth/quotas, registry/signing, native Win/macOS/ARM, remote CI, independent
audit and representative 72-hour soak. Development checkpoint only.

## Verified distribution and storage
- Full prior regression passed. 168 Firestore source and 168 dist checks,
  PostgreSQL 97, MariaDB 191, MongoDB 137, Redis 119, private cleanup 41,
  actual Chrome hybrid 25; 169 Rust tests, SBOM 91 components, VSIX and
  dist checksum verification. No production test claims.
- Compiler 2,451,952 B (+8192). Firestore read/write examples each
  412,144 B; all existing native/Wasm examples unchanged in size.
  Optional Firestore developer archive 6,846,870 B, not embedded in
  unrelated programs. Selective profile 3,031,013 B ZIP, 10,307,978 B
  expanded, 180 files, verified native and Wasm prebuilt without
  Rust/Cargo PATH and optional runtime isolation. libcurl/Java/emulator
  installed separately, not bundled.
- Next milestone production transport plan recorded in
  docs/firestore-production-design-alpha48.md. Separate cloud HTTPS
  and auth mode, live integration requires authorized test project.
