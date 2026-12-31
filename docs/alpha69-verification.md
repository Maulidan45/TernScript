# TernScript alpha.69 verification summary

Verified development candidate, not stable 1.0.0.

- 236 Rust tests passed, one existing ignored, workspace Clippy and fresh build. Canonical shape tests, exact typed CFG transfer and lexical nested match tests.
- 104 stage operations/24 actual executions and 76 CLI checks/28 actual native/Wasm executions including module and locked package. Previous Option69/22 and Result84/28 and loan/reborrow, Text, List, nested and package suites passed.
- 168 baseline comparisons against alpha.68: 111 byte-identical IR and 57 identical rejections. Four former rejection fixtures intentionally adjusted to still-invalid nested loans because previously excluded owning nesting is now permitted.
- All 90 enumerated source gates passed, including isolated databases, HTTP, Wasm and browser. 122 distribution artifacts verified; exact distribution post and 8 isolated developer profiles without Rust/Cargo PATH passed.
- 28 Windows x64 PE cross-links and 21 actual ARM64 ELF executions under QEMU (9 scalar,12 runtime), 8 signed-package checks. Actual Windows runtime/mobile/physical ARM hardware certification pending.
- Real offline browser: 87 Chrome + 87 WebKit assertions. Bounded scalar evaluator only.
- Compact SQLite executable 1,454,640 B vs 2,453,168 B default; compact Todo link only.
- Official pinned RustSec audit: 82 dependency records, zero vulnerabilities/warnings. No independent application/security audit claim.
- Owning record types, comprehensive safe async I/O, physical platforms, independent security review and final 72-hour soak remain required for production 1.0.

See verification-*-alpha69, dependency-audit-alpha69, compact-size-alpha69, browser and platform logs.
