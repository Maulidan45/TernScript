# TernScript alpha.67 verification summary

This is a development candidate, not stable 1.0.0. Verified fresh alpha.67
source and exact distribution artifacts after two cloud resets.

- 220 Rust tests passed, one existing ignored; workspace Clippy and build.
- 17 resource-control-flow tests (including 5,184 exhaustive branch pairs),
  88 actual stage operations, 69 CLI checks with 22 actual native/Wasm
  executions, and 168 baseline parity checks (111 identical IR, 57 identical
  rejections). Prior loan/reborrow, Text, typed List, package and nested
  language suites passed. Identical old/new Wasm List capacity test had
  transient host timing failures; unchanged full suite passed on retry.
- All 90 enumerated source gates, including isolated databases, local HTTP,
  browser and Wasm suites, passed; corrected two environment/test invocation
  issues and reran the unchanged tests. Dist post suite passed.
- Windows 26 PE32+ cross-links, ARM64 19 actual ELF executions under QEMU
  and 8 signed-package checks. No claim of current actual Windows execution
  or physical ARM/mobile hardware certification.
- Real offline browser preview: 87 Chrome + 87 WebKit assertions. Browser
  preview is a scalar evaluator, not an unrestricted native compiler.
- 8 isolated selective developer packages passed without Rust/Cargo PATH.
  Compact SQLite output verified: 1,454,640 B vs default 2,453,168 B.
- Pinned official RustSec snapshot audit: 82 dependency records, zero
  vulnerability advisories or warnings; not independent security review.
- Exact candidate long-duration stability remains unverified after cloud
  resets. Broad generalized ownership, safe async I/O, physical platform
  verification, independent security review and final 72-hour soak remain
  required for production 1.0.

See the associated verification-*-alpha67, dependency-audit-alpha67,
compact-size-alpha67, and browser/platform evidence in docs/.
