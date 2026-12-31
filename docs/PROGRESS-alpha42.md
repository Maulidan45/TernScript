# Progress log — 0.1.0-alpha.42
Date: 2026-12-29 WIB. Alpha.1–41 remain separate checkpoints.

## Implemented
- First working NoSQL driver: native standalone TernDB Redis literal
  namespace and key, fixed AUTH/GET/SET/EXISTS length-framed RESP2,
  signed 64-bit integer values, explicit missing check/fail-stop.
  Independent database_redis effect, root manifest/operator grants
  and optional separate libtern_redis.a; no arbitrary commands,
  plaintext fallback, redirects, or automatic mixed runtimes.
- Operator private password and CA files, anchored nofollow validation,
  canonical path, user-owned private modes, zeroized temporary buffers,
  Rustls verified localhost TLS, restricted server ACL and explicit
  three-second socket I/O deadline. Test server Redis 8.0.2 from
  verified official Debian packages, ephemeral files and synthetic data.
- Core, SQLite, Redis, web selectable prebuilt developer profile packaging
  tool. Select only needed archives, keep notices and checksums.
  Existing system LLVM and C driver/linker are required; not a full
  clean-OS installation, no database servers bundled.
- Prior SQLite, PostgreSQL, SSR/Wasm and cross-layer work retained;
  user wants simple syntax and lightweight project storage even for
  larger projects. PostgreSQL writes, MySQL/MariaDB, MongoDB,
  Firebase Firestore/Realtime and full-stack external drivers remain open.

## Verification
- Rustfmt, Clippy warnings denied, offline pinned build and 166 Rust tests.
- 119 actual Redis integration checks (TLS1.2 and TLS1.3 separately,
  CA and hostname validation, missing key, bounds, exact integer,
  malformed/oversized bulk value, privilege/namespace, grants,
  alternate TLS peer stalls at authentication and query, plain TCP denied).
  Actual native redis app 1,731,056 bytes without system/runtime server
  dependencies; Redis itself not bundled.
- Redis test server packages from official Debian:
  redis-server 8.0.2-3+deb13u3 SHA256 16b5435d05745503f29c8b4ced5bdce3e800ae5370d5f70e6519664d7515cb0f;
  redis-tools same version ca91969383b5e9ea7f278dde513e2bc444914961e19e7d94cda7745a95f6686a;
  liblzf1 3.6-4+b3 1f7677f1098f9f643806d64a2ed54d14bcd5954e71b63c2aa1e9bb7bcd84d783.
  Verified SHA and local extraction only; no global service or user VPS.

## Stable-release blockers
Generalized types/heap/lifetime/MIR, standard-library breadth, frontend
component/hydration/router, async/public networking/multiuser
authorization/quotas, SQL/NoSQL breadth, native Windows/macOS/ARM,
remote CI, signed releases, independent security review, representative
72-hour soak. Production 1.0 not ready.

Synthetic route/panel size regression: 1, 4 and 16 distinct independently
compiled typed native HTTP routes all responded correctly to live
loopback requests. Their executables each measured 1,858,056 bytes
(ELF alignment can hide small code differences). Compiled reactive
UI logic for 1/4/16 panels measured 499/1,004/2,992 Wasm bytes.
Panel-specific browser interaction not tested in this fixture; actual
hybrid/Todo browser regressions separately maintained. No claim about
arbitrarily large applications or media/data sets. See
docs/scale-size-alpha42.json.

Prebuilt developer measurement repeated without Rust/Cargo on PATH:
compiler 2,419,112 B, standalone system-linked Wasm linker 5,634,096 B;
existing 16 shared system libraries total 166,885,336 B plus C tools.
Selected DB archive 10,518,412 B or Redis archive 14,047,578 B
are separate; no duplicated Rust LLVM. SQLite 2,380,400 B and PostgreSQL
362,976 B generated outputs match alpha.41 exactly. Redis generated
1,731,056 B. See docs/developer-size-alpha42.json.

Existing full regression suite PASS; independent dist compiler reran
119 Redis, 70 PostgreSQL and 25 actual sandbox-enabled Chrome hybrid
assertions. 88 Cargo SBOM entries, VSIX and updated dist checksums.
All earlier SQLite, PostgreSQL, hybrid and Todo native/Wasm reference
artifact sizes unchanged; compiler grew 4,096 B, new driver archive
separate. Actual browser local transfer unchanged (57,581/66,765 B
cold and reload); no compression or production cache claim.
Core, SQLite and Redis prebuilt ZIP profiles independently extracted and
verified, including notices and selected-runtime isolation: 1,483,677,
4,246,589, and 4,754,738 compressed bytes. System dependencies and
database servers excluded; expanded sizes and hashes recorded in
docs/minimal-profiles-alpha42.txt.
Web profile ZIP (HTTP/SQLite/full/task/text, no Redis) 15,430,325 B
compressed, 60,803,301 B expanded, independently verified native server
and Wasm hybrid build and missing Redis archive denial.
