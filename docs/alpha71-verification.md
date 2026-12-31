# TernScript alpha.71 verification summary

Verified development candidate, not stable 1.0.0.

- 243 Rust tests passed, 1 existing ignored, workspace Clippy/fresh build.
- Node CLI catches errors, emits diagnostics synchronously to stderr and sets nonzero exit status with natural shutdown (not forced process.exit). Exact stress Wasm SHA 0d7f62cc6fc653973599201611c3d0a64eb460d79b7314c7d9fdd889f6d8567d; 100/100 completed stage, 100/100 exact target, 100/100 distribution post on Node v24.24.0, original expected TERN-R0502 and output retained. Max 0.5481s across all runs. 6 other actual CLI outcomes per phase. No engine flags, timeout suppression or skipping. Default List102 also passed. Prior alpha.69 timing investigation remains preserved; this is strong local evidence, not proof for every Node version/host.
- Previous owning record98/28, recursive76/28, Option69/22 and Result84/28, loan/reborrow, Text, List and package suites passed. 168 legacy comparisons vs alpha.70: 111 byte-identical IR and 57 identical rejections.
- 90/90 source checks, 128 verified distribution artifacts, exact post and 8 isolated developer profiles passed.
- 30 Windows x64 PE cross-links, 23 actual AArch64 QEMU ELF runs, 8 signed-package operations. Physical hardware and broad actual Windows runtime remain unverified; 174 real browser preview assertions.
- Compact SQLite 1,454,640 B vs 2,453,168 B, compact Todo only linked. Pinned official RustSec 82 dependency records, zero advisories/warnings, not independent security review.
- Comprehensive safe async I/O, physical platforms, independent review and unchanged final72-hour soak remain required.

Evidence: node-runner-alpha71-stage/target/post.json, verification-*-alpha71, and prior list-engine-alpha69.md.
