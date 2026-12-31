# Alpha.77 gate 4 - verified scoped load, stability and efficiency (30 December WIB)

Verified local Linux x86-64 native embedded Todo, private SQLite and bounded synthetic workload. Not a public production capacity claim, proof of millions of simultaneous requests, independent security certification or official 72-hour soak.

- 258 Rust tests passed, 1 existing ignored; workspace Clippy and fresh release build. Static embedded responses borrow immutable bytes across the dispatcher; cached host/origin boundary unchanged. Dynamic responses own their data.
- 49,152 exact read/static-mix requests across 48 matrix cells (up to 64 concurrent clients). All acknowledged disjoint write transitions, controlled restarts, exact snapshot backup/restore and distinct compatible rollback passed. Peak observed local throughput 2,674.9 requests/s, not public service capacity.
- Release native embedded app 4,107,952 B; compact 2,679,344 B (34.78% smaller). Median observed server RSS 8,259,584 B release, 7,247,872 B compact; release median 2,077.8, compact 2,315.9 requests/s. Single pinned trials, no universal throughput claim.
- Actual sustained mixed rehearsal 90.095s: 59,675 correct responses, zero errors, 7 controlled restarts, peak RSS 7,585,792 B, peak store 12,328 B, final SQLite integrity and exact expected rows. Not official soak.
- 100/100 source gates, 141 exact distribution artifacts, exact post and 10 isolated install profiles including compact fullstack. 35 Windows cross-linked PE previews, 29 actual ARM QEMU examples; physical certification remains open. 200 exact Node default-engine trap exits.
- Pinned dependency audit 82 records, zero known advisories or informational warnings; offline yank status unchecked. Independent review and real apps are gate 5; representative frozen 72-hour continuous soak is gate 6. Private GitHub main will be updated only after the verified exact local commit (no force, no public repository).

See docs/alpha77-load-summary.json, the five exact workload reports, alpha76 baseline evidence and docs/production-readiness.md.
