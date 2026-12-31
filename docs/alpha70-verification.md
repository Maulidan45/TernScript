# TernScript alpha.70 verification summary

Verified development candidate, not stable 1.0.0.

- 243 Rust tests passed, 1 existing ignored, workspace Clippy and fresh build.
- Explicit owning nominal structs, complete named unpack, recursive typed cleanup, exact nominal CFG and field transfer. 126 stage operations with 24 real native/Wasm executions; 98 CLI checks with 28 actual executions including imported public owner records and locked packages. Previous recursive variants 76/28, Option69/22, Result84/28 verified.
- 168 baseline comparisons against alpha.69: 111 byte-identical IR and 57 identical rejections. Existing ordinary copyable records retain their prior restrictions.
- All 90 enumerated source gates passed, including isolated databases, HTTP, Wasm and browser. 128 distribution artifacts verified; exact distribution post and 8 isolated developer profiles without Rust/Cargo PATH passed.
- 30 Windows x64 PE cross-links and 23 actual ARM64 ELF executions under QEMU (9 scalar,14 runtime), 8 signed-package checks. Actual Windows runtime/mobile/physical ARM hardware certification pending.
- Real offline browser: 87 Chrome + 87 WebKit assertions. Bounded scalar evaluator; owning structs check but require full runtime.
- Compact SQLite executable 1,454,640 B vs 2,453,168 B default; compact Todo link only.
- Official pinned RustSec audit 82 dependencies, zero advisories/warnings. No independent security audit claim.
- The full default Node List suite passed in this run; the prior intermittent stress timeout remains documented and requires further stability evidence. See docs/list-engine-alpha69.md for the prior reproduction. No new production claim.
- Comprehensive safe async I/O, physical platforms, independent review and final 72-hour unchanged candidate soak remain required.

See verification-*-alpha70, dependency-audit-alpha70, compact-size-alpha70, browser and platform logs.
