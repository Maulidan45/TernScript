# Alpha.74 integrated gate 1 — verified development candidate (30 December WIB)

Verified supported native async, concurrency and ownership foundation. This is not stable 1.0 and does not claim unsupported general async network/DB I/O or physical platform certification.

- 254 Rust tests passed, 1 existing ignored; workspace Clippy and fresh release build.
- 68 typed receive, 56 timed send, 67 direct Text/List owner cancellation/cleanup, 74 actual granted async private-file integer operations. Rust worker cancellation bound test, runtime owned descriptor cleanup on normal/group deadline/invalid/deadlock/budget. Existing cooperative task and copyable frame tests pass. No arbitrary blocking I/O or loans/nested heap-owner values across suspension.
- 313 existing async context/branch/loop/aggregate operations, 168 legacy checks (111 byte-identical IR,57 identical rejections). 200/200 default-Node trap exit executions. Doctor14.
- 95/95 source, 138 exact distribution artifacts, exact post and 8 isolated installation profiles. 34 Windows PE cross-builds and 28 actual ARM QEMU examples (including mixed async heap and granted/denied async private-file I/O), signed8,174 browser assertions. Windows file async capability still unsupported; actual platform certification in gate 3.
- SQLite compact 1,454,640 B vs 2,453,168 B. Pinned dependency audit82 records zero known advisories/informational warnings, no yank check offline; not independent security review.
- Gate 1 supported foundation evidence complete. Broader network/database integration and stdlib are alpha.75 gate 2 scope; unsupported operations remain fail-closed. Native platform installer/physical validation .76; load/efficiency .77; independent security and real deployments .78; frozen continuous 72h soak .79. No paid resources. Private GitHub main remains verified .72, next push .77.

See docs/production-readiness.md, async-timed-receive-alpha74-design.md, async-owned-frames-alpha74-design.md, async-file-int-alpha74-design.md and exact gate1 logs.
