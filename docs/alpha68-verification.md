# TernScript alpha.68 verification summary

Verified development candidate, not stable 1.0.0.

- 230 Rust tests passed, one existing ignored, workspace Clippy and fresh build.
- 26 affine resource tests (including 5,184 existing exhaustive branch pairs), 112 stage operations, 84 owning Result CLI checks with 28 actual native/Wasm executions; previous owning Option 69 checks/22 executions and 168 baseline comparisons (111 identical IR, 57 identical rejections). Prior loan, reborrow, Text, List and package suites passed.
- All 90 enumerated source gates passed, including isolated databases, HTTP, Wasm and browser. Initial components-host invocation had a wrong relative file path; corrected to compile and test the exact candidate Wasm (93 assertions). One List capacity Wasm host timing failure: old/new IR and Wasm identical, both expected traps in isolated run, unchanged full suite passed on retry.
- 119 distribution artifacts verified; exact distribution post and 8 isolated developer profiles without Rust/Cargo PATH passed.
- 27 Windows x64 PE cross-links and 20 actual ARM64 ELF executions under QEMU (9 scalar, 11 runtime), 8 signed-package checks. Initial Windows cross runner used stale emitter before fresh build; rerun with exact emitter passed. Actual Windows runtime/mobile/physical ARM hardware certification pending.
- Real offline browser: 87 Chrome + 87 WebKit assertions. This is a bounded scalar preview, not unrestricted native compilation.
- Compact SQLite executable 1,454,640 B vs 2,453,168 B default; compact Todo link only, not full runtime certification.
- Pinned official RustSec snapshot audit 82 dependency records, zero vulnerabilities/warnings. No independent security audit claim.
- Generalized ownership, safe async I/O, physical platform verification, independent security review and final 72-hour soak remain required.

See verification-*-alpha68, dependency-audit-alpha68, compact-size-alpha68, browser and platform evidence.
