# Progress log — 0.1.0-alpha.48
Date: 2026-12-29 WIB. Alpha.1–47 remain separate checkpoints.

## Implemented
- Actual **cloud-client HTTPS transport code** separate from Firestore
  emulator: `firestore_cloud_open(project,auth_mode)` plus signed64
  get/exists/create-only insert. Fixed https://firestore.googleapis.com,
  default database, non-demo project, system CA, TLS >=1.2 peer/hostname
  verification, no proxy/netrc/redirect or user network endpoint.
  No cloud-to-local fallback or mixing with other runtime.
- Explicit Firebase ID token vs IAM Google OAuth mode in source,
  manifest, runtime project/mode/enablement, independent write grant.
  Protected 0600 single-link token file within canonical 0700 directory,
  anchored/no-follow and reread on operation for operator token rotation;
  no credential URI, argv, raw env or log. Local ID JWT metadata checks
  RS256/kid, issuer/audience, subject, time/expiry; recognizable Firebase
  JWT denied in IAM mode. These are **untrusted metadata prechecks**,
  not signature/authentication proof. Google service must validate;
  IAM mode bypasses Rules so backend app must check user authorization.
  No token issuance/refresh; no emulator owner token.
- Actual controlled local HTTPS fixture using native libcurl 8.14.1:
  46 TLS/permission/shape/mode/token checks, 22 observed HTTPS requests,
  real TLS1.2 and TLS1.3, correct/wrong trusted CA and hostname,
  synthetic tokens both modes and rotated token, 401/403/404/409,
  no redirect/retry, timeout/size/shape denial and denied write. Fixture
  mapping is cfg(test) only; Cargo-injected SSL CA environment excluded
  by executing its exact compiled test binary with clean environment.
  No live Google service or real credentials. 101 native compile/config/
  credential/endpoint/link checks including mode metadata mismatch,
  application binary build, no test mapping strings, missing write grant
  denies before network. Cloud native app 428,528 B.
- 169 workspace Rust unit tests plus separate actual TLS fixture,
  rustfmt and Clippy with warnings denied, pinned offline release.
  Prior regression/distribution work separately recorded.
- **Actual Firebase production connectivity/auth still unverified.**
  A real authorized test project and securely provisioned token are
  needed for live service tests; user has not authorized such access.
  Code is a production-transport development checkpoint, not certified.

## Next / stable gates
Alpha.49: fuller database operations and practical data types,
including safe narrow update/delete with explicit grants and
concurrency precondition, only synthetic real local fixtures.
Alpha.50 full-stack database integration; .51 types/heap/MIR; .52 UI
components; .53 routing/SSR/hydration; .54 concurrency; .55 API
authorization; .56 resources; .57 registry/signing; .58 Win/macOS/ARM;
.59 load/security/independent review; .60 evaluate Beta. Actual results
determine order. Remote CI, production DB validation and representative
72h soak still required; no stable production claim.

## Verified distribution and storage
- Full prior regression passed; 101 native cloud config tests on source
  and dist, 46 actual local HTTPS transport checks and 22 observed
  synthetic local requests, 168 emulator source/dist tests, PG97,
  MariaDB191, MongoDB137, Redis119, temp cleanup41 and real Chrome25.
  Rustfmt, 169 Rust workspace tests (one fixture-specific ignored and
  independently run), Clippy warnings denied, SBOM91, VSIX and dist
  checksums verified.
- Compiler 2,460,144 B (+8192). Shared Firestore native runtime means
  emulator and cloud read examples 428,528 B (+16,384 for emulator),
  cloud-write example 436,720 B; all non-Firestore reference application
  sizes unchanged. Optional runtime archive 6,963,140 B. Separate
  installed system curl/LLVM/Java/server footprint.
- Firestore profile 3,059,011 B ZIP, 10,432,475 expanded, 180 files,
  isolated native/Wasm prebuilt no Rust/Cargo PATH, optional library
  isolation verified. No live Firebase validation or complete
  clean-install size claim.
