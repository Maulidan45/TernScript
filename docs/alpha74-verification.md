# Alpha.74 verification summary

- 250 Rust tests passed, 1 existing ignored; workspace Clippy and fresh release build.
- 68 native typed timed receive build/run/check operations debug/release/size, runtime3 tests: Option<Int>, full Int64, zero timeout, FIFO, fixed timer table max64, group cancellation and no stale timers. LSP completion; no new syntax/descriptor layout, no general async I/O or heap ownership across await.
- 313 existing async context/branch/loop/aggregate operations, 168 legacy comparisons (111 identical IR,57 identical rejections). 200/200 default Node trap exits exact across target/post. Doctor14.
- 92/92 source, 132 verified distribution artifacts, exact post and 8 isolated packages. 32 Windows PE cross links, 25 actual ARM64 QEMU examples, signed8, 174 browser assertions. Not physical Windows or ARM certification.
- SQLite compact 1,454,640 B vs 2,453,168 B; pinned RustSec 82 records, zero known advisory/warning; yank status not checked offline.
- Alpha.72 main remains verified private recovery checkpoint. Alpha.74 local checkpoint only; next push .77. See production readiness checklist for concrete gates. Safe async I/O, heap cleanup, physical platforms, independent review and frozen72h soak remain required.

See docs/async-timed-receive-alpha74-design.md and exact verification evidence.
