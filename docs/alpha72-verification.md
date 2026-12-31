# TernScript alpha.72 verification summary

Verified development candidate, not stable 1.0.0.

- 245 Rust tests passed, 1 existing ignored, workspace Clippy and exact fresh build.
- Read-only doctor capability inventory: two Rust unit tests and 14 actual CLI checks per stage/target/post. No execution of tools, file changes, network use, or disclosure of absolute configuration paths. Presence is not execution proof.
- Exact Git checkout verifier checks committed bytes and vendor SHA256. In a disposable previous alpha.70 checkout with core.autocrlf=true, 2849/3773 vendor files mismatched before global byte-preserving attributes; protected clean checkout had 0/3773 mismatches and all 5588 tracked Git blob contents matched. Alpha.72 integrates this policy and explicit Linux workflow Rustup/Cargo paths. Native Windows remote workflow has not been re-run; actual alpha.67 jobs failed at setup/checksum and these are corrective changes.
- 200/200 exact default Node stress runs across exact target and distribution post, original fault status/output preserved (prior .71 300/300). Other legacy tests and 168 parity comparisons vs alpha.71 remain identical (111 IR,57 diagnostic).
- 90/90 source checks, 128 verified distribution artifacts, exact post and 8 isolated developer profiles passed.
- 30 Windows x64 PE cross-links, 23 actual ARM64 ELF QEMU runs, 8 signed-package checks,174 real browser preview assertions.
- Compact SQLite 1,454,640 B vs 2,453,168 B. Official pinned RustSec audit 82 dependency records, no vulnerabilities/warnings; not an independent security audit.
- Private recovery push and fresh remote clone verification are subsequent actions; do not equate these development tests with physical platform certification or stable1.0. Safe async I/O, physical platforms, independent review and final72h unchanged soak remain required.

See recovery-alpha72-design.md, recovery-ci-alpha72.txt, recovery-crlf-alpha72.txt, node-runner-alpha72-target/post.json, verification evidence and audit.
