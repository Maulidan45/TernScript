# Progress log — 0.1.0-alpha.43
Date: 2026-12-29 WIB. Alpha.1–42 remain separate checkpoints.

## Implemented
- TernUI ui.set_classes accepts literal scoped element ID and bounded CSS
  class list (empty or up to 32 unique ASCII tokens / 512 bytes, max 64
  bytes per token), enabling Tailwind ordinary utilities, responsive and
  hover prefixes, negative classes and fractions. Supports literal
  alternatives in event callbacks. Rejects arbitrary bracket values,
  control characters, quotes, URLs and selector syntax. Host independently
  checks pointer arguments, invocation, grant, token shape and scoped
  element, validates all before mutation, changes only class attribute.
  No raw style/HTML or untrusted dynamic CSS; authored CSS remains trusted.
- Actual official Tailwind CSS v4.3.5 standalone Linux x64 CLI (release
  asset SHA256 e47695cee3f0d90623a91f3939b08bdee610eb5ad99340adff9d4145b284d6cc
  verified against GitHub API asset digest). Explicit source(none),
  @source for .tern and HTML, minified style.css 6,693 bytes (gzip
  2,202 B), license retained. Build tool 108,967,904 bytes not shipped
  or run at app runtime. No CDN/Tailwind/Node runtime needed to serve
  static app. Existing Wasm host supports safe classes, UI created
  nodes/event handlers removed on dispose.
- Real Tailwind styled reactive counter example and deploy-only ZIP.
  Actual compiled Wasm 1,094 B; actual full assets 50,635 B, estimated
  gzip 15,545 B. ZIP 21,827 B including license/readme/checksums;
  source project and system tooling not included.
- Existing SQLite, PostgreSQL, Redis and frontend/backend tools retained.
  User's priorities: simplicity, memory/storage footprint, security and speed.

## Verified
- Rustfmt, Clippy warnings denied, 166 Rust tests, pinned offline build.
- 41 source UI-policy/compiler/manifest checks; 90 independent forged
  Wasm ABI/scope/mutation checks. LSP class completion verified.
- 29 real sandbox-enabled Chrome 159 Tailwind checks, minified CSS
  reproducible byte-for-byte, responsive padding (16/32px), actual
  computed typography/background/hover styles, reactive clicks and class
  change, root disposal, CSP, no external requests. Cold and reload
  transfer both 52,135 B on same-origin no-store/uncompressed test.
  No production caching claim.
- Current prebuilt compiler 2,431,400 B; prior SQLite (2,380,400 B),
  PostgreSQL (362,976 B), Redis (1,731,056 B) app sizes unchanged.
  Existing hybrid/Todo localhost browser payload grew 979 B from safe
  host class handling, now transfer 58,560 / 67,744 B respectively.
  System/shared library footprint separately measured. New 21.8 KB
  static example ZIP does not include the external CSS build tool.
- Full production readiness still blocked: broader types/heap/MIR,
  general reusable declarative UI/router/hydration, async/public backend
  authorization/quotas, DB driver breadth, remote registry/signing,
  native Win/macOS/ARM, remote CI, independent audit and 72h soak.

Additional preparation: actual rootless MariaDB 11.8.9 local bootstrap
and restricted TLS-only SQL client query succeeded (sum 60, TLS cipher
verified); TernDB connector not yet implemented. Next SQL milestone
can begin with ready local test server. Found and reproduced a failed
managed build leaving 15,312 B of temporary objects/binary because
process::exit skips Rust destructors; isolated test left unmanaged
artifact unchanged and cleanup performed. Schedule explicit private
temp cleanup fix and tests next. See mariadb-feasibility-alpha43.md and
temp-storage-repro-alpha43.json.

All previous regression checks PASS, including actual PG70/Redis119.
Dist compiler reran 41 class compiler tests and 40 packaged Tailwind
browser assertions, 25 actual mixed SSR/Wasm Chrome assertions.
Core 1,508,659 B and web 15,454,812 B compressed developer profiles
now include Tailwind source and precompiled CSS, tested isolated
without Rust/Cargo on PATH, with existing system dependencies.
Static deploy-only demo ZIP independently checked and delivered.
All previous SQLite/PG/Redis, hybrid/Todo native and Wasm outputs
unchanged. 88 Cargo SBOM components, VSIX, dist checksums verified.
