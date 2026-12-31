# Progress log — 0.1.0-alpha.46
Date: 2026-12-29 WIB. Alpha.1–45 remain separate checkpoints.

## Implemented
- Native standalone MongoDB driver: exact C/BSON 1.30.4, actual MongoDB
  7.0.50 loopback TLS and SCRAM-SHA-256. Explicit profile grant, private
  password/CA file, no user-defined URI, strict CA and IP hostname check.
  `mongo_get_int`, `mongo_exists`, `mongo_insert_int` use official
  BSON/driver routines, exact `{_id: string,value: Int64}` with literal
  identifiers, no arbitrary filters, malformed/duplicate fields rejected.
  Independent write manifest/operator grant and restricted DB role,
  acknowledged new insert only; duplicate key never overwrites.
  137 actual TLS/SCRAM/BSON/permission/role/deadline tests passed,
  including wrong CA, wrong hostname signed by trusted CA, no open-only
  success with incorrect credentials, numeric bounds, missing and
  malformed documents, source-built binary and lazy link.
- Fail-stop 3-second end-to-end watchdog independently verified against
  a blocked operation in a subprocess, no driver retry; hard timeout may
  have no diagnostic, write outcome may remain ambiguous. Native app
  408,040 B, optional system driver not bundled. Actual driver shared
  link closure 19,434,536 B incl shared system files; 4,749,080 B of
  newly extracted local driver/dependency shared files, DB server/data
  separate. Unrelated apps do not link the MongoDB client.
- Actual Firestore emulator 1.19.8, pinned official jar SHA, Java 21:
  8 real local REST checks passed twice, Int64 min/max, denied ordinary
  unauthenticated requests, emulator admin create/read/patch, duplicate
  and missing status. No Firebase production account touched; Bearer
  owner is emulator-only admin bypass, not a production credential.
  No TernScript Firestore connector yet. See docs/firestore-feasibility-alpha46.txt.
- Prior full verified alpha.45 preserved; actual full regression
  and distribution checks, no production claim.

## Remaining before stable 1.0
Generalized types/heap/MIR, fuller reusable UI/router/hydration,
async/public backend authorization/quotas, DB driver breadth (including
Firebase emulator and real authenticated production service, Mongo
update/delete/generalized docs, remote TLS and HTTP integration),
remote registry/signing, native Win/macOS/ARM, remote CI, independent
security audit and actual representative 72-hour soak. Development
checkpoint only, not stable or production certified.

## Verified distribution and storage
- Rustfmt, 169 Rust tests (including actual fail-stop watchdog subprocess),
  workspace Clippy warnings denied, pinned offline release. All prior
  regression passed, source and dist 137 MongoDB/191 MariaDB/97
  PostgreSQL checks, Redis 119, 41 temporary cleanup, and 25 real
  Chrome mixed Wasm/SSR assertions. 90 Cargo SBOM components, VSIX
  and dist checksums verified.
- Compiler 2,443,760 B (+4096); native MongoDB reader and writer examples
  each 408,040 B. Native Hello, SQLite, PostgreSQL, Redis, MariaDB,
  hybrid and Todo applications and Wasm examples unchanged from alpha.45.
  Optional MongoDB developer archive 7,059,666 B, absent from unrelated
  applications. Browser local cold/reload transfer unchanged (hybrid
  58,560 B, Todo 67,744 B); existing system dependencies separately
  measured.
- MongoDB-only profile 3,055,470 B ZIP (10,512,047 expanded, 180 files),
  verified prebuilt native/Wasm builds in isolated environment without
  Rust/Cargo PATH and optional runtime isolation. Extra driver/system
  libraries and database server not embedded; no clean OS total claim.
