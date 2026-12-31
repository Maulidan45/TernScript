# Alpha.75 integrated gate 2 - verified development candidate (30 December WIB)

Verified scoped native full-stack reference application, database and standard library. Not stable 1.0 or public production certification.

- 254 Rust tests passed, 1 existing ignored; workspace Clippy and fresh release build.
- PASS 80 standalone native embedded-app browser, exact data backup/restore and executable rollback checks; local only, no Node runtime proxy.
- PostgreSQL: 117 real TLS, integer binding, result/error, permission, deadline, lazy-load and generated binary checks passed; binary 357104 bytes.
- PASS 16 actual offline TernDB backup/restore CLI operations; integrity, exact restored rows, lock, permissions, symlink/hardlink, never overwrite.
- PASS 18 native/Wasm build/run/denial operations, 90 finite input values and 35 invalid inputs per profile, negative zero/subnormal/loan checks.
- 98/98 source gates, 141 exact distribution artifacts, exact post and 8 isolated installation profiles. 35 Windows cross-linked preview executables and 29 actual ARM QEMU examples; no physical platform certification. 200 default-Node exact exit/output runs.
- SQLite compact 1,454,640 B vs 2,453,168 B. Pinned dependency audit 82 records, zero known advisories/informational warnings; no yank check offline.
- Reference profile is Linux x86-64 single-operator loopback, separate existing TLS/auth profiles. No general async network/DB, broad connector or authenticated embedded public UI support. Gate 3 installation/platform, gate 4 load/efficiency, gate 5 independent audit/real deployments, gate 6 72h soak remain. Private main remains alpha.72; next push .77.

See docs/production-readiness.md, fullstack-native-app-alpha75-design.md and exact gate2 logs.
