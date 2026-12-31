# Progress log — 0.1.0-alpha.56
Date: 2026-12-29 WIB. Alpha.1–55 are preserved checkpoints.

## Measured footprint optimization
- Runtime language semantics and the default release optimization profile
  are unchanged. Added opt-in Cargo compact profile (`opt-level = "s"`)
  for the ten native runtime libraries. No security bounds, checks,
  feature removals, or dependency substitutions used for size reduction.
- Exact shared-object runtime pooling: regular alpha.55 archives
  113,372,920 B to 62,412,274 B including indices/manifest (44.95% less);
  2,252 object references to 250 unique byte-identical objects. Compact
  archives 95,495,566 B to 55,841,839 B (41.52% less). Each pool produced
  15 byte-identical native executables compared with the corresponding
  conventional archives in relocated directories, including spaces.
  Linux GNU archive/linker subset only; not a Windows format.
- Compact executable comparison on same alpha.55 compiler/source: Hello
  14,376 B unchanged; SQLite 2,380,400 → 1,422,832 B; typed HTTP
  1,878,536 → 1,468,936 B; Todo 3,957,424 → 2,594,352 B;
  scoped users 3,949,232 → 2,594,352 B. Repeated local HTTP, TLS and
  SQLite tests had zero request errors, including scope denial and
  persistent restart. Median observed peak RSS 8,892,416 → 7,651,328 B.
  Timing subject to shared-host variability; no production speed claim.
  Default remains regular release; compact is explicit.
- Full alpha.55 original ZIP 88,583,061 B: exact-content repack to
  27,320,083 B .tar.zst (69.16% less) and 21,981,172 B .tar.xz (75.19%
  less). All 6,351 paths, bytes, permissions and SHA256 verified;
  normalized archive times. That is download size, not installed size.
- Selective runtime distribution and auditable lossless repacking;
  `runtime-profile-ab-alpha56.json`, `runtime-pool-compact-alpha56.json`
  and `compact-regression-alpha56.txt` preserve measured evidence.
  Compiler 2,509,296 B, external LLVM19 and C linker still required.

## Verification
- 176 Rust workspace unit tests, Clippy/rustfmt, controlled local TLS
  fixture 63/45, and regular broad source regression completed.
- All 3,298 counted compact profile checks plus uncounted native DB tests:
  HTTP/TLS grants, user authorization/quota, persistent DB, remote-driver
  fixtures, native/Wasm, language ownership/collections, tasks,
  filesystem/CLI JSON, actual browser hydration and Todo.
  One test harness missing os import corrected and unchanged assertions
  rerun; no runtime or semantic limit changes.
- All final distribution post-regressions completed (source and dist);
  seven regular selective packages, two all-runtime pooled packages and
  four additional compact packages verified in isolated environments.
  Regular all-runtime pooled ZIP 15,989,524 B / 66,049,953 B expanded;
  compact all-runtime pooled ZIP 14,428,563 B / 59,479,534 B expanded.
  Core-only ZIP 1,535,245 B. Both pooled variants link 15 examples
  byte-identically to their own ordinary archives. Runtime package size
  excludes external OS LLVM19/C toolchain and full source/vendor tree.

## Remaining
Native Windows without WSL is the next explicit priority: see
docs/platform-design-alpha57.md. Actual Windows/macOS/ARM execution and
broader mobile developer pathways, general ownership/MIR/async, deployment,
remote registry/signing, external audit and real representative unchanged
72-hour soak remain release gates. This is a development checkpoint,
not production 1.0 certification.

### Final alpha.56 A/B rerun
Three alternating rounds each: HTTP 16 clients 3,072 requests/variant;
HTTP 32 clients 6,144/variant; scoped TLS/SQLite 384/variant plus
authorization denial and persistent restart. Zero errors. Observed median
HTTP16 428.06→723.26 req/s, HTTP32 341.92→741.37 req/s; TLS/SQLite
42.978→37.094 req/s, median peak RSS 8,949,760→7,585,792 B. Host load and
workload matter; smaller is not always faster. Default release unchanged.
All three scaling cases (1/4/16 routes/panels) passed for both variants
after setting the missing wasm-ld harness environment. Full measured
evidence: docs/runtime-profile-ab-alpha56-final.json.
