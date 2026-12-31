# Alpha.78 gate 5 - scoped internal security review and actual reference application verification (30 December WIB)

The initial Linux native local profile and separate scoped HTTPS application are verified against the reviewed boundaries. This is an internal audit and defensive testing, not independent external penetration testing, public multi-tenant embedded certification or actual Windows/mobile/physical ARM validation.

- 258 Rust tests passed, 1 existing ignored; workspace Clippy, fresh release build.
- PASS 26 actual offline TernDB backup/restore CLI operations; integrity, exact restored rows, lock, permissions, symlink/hardlink, never overwrite.
- PASS 74 native embedded adversarial request and real cross-origin browser checks; exact data preserved. Single-operator loopback only.
- PASS 97 actual TLS tenant workspace operations, authenticated owner isolation, scope denials, durable restart/backup/restore and no credential leakage.
- Confirmed historical checksum-only restore gap for rehashed malformed header/page-one; runtime previously rejected on open. Candidate now rejects malformed canonical generated header and root schema b-tree envelope before publication, including rehashed invalid pages, verifies valid larger interior schema b-tree; full integrity still on open. SHA256 not authentication. Windows installer preview adds actual streamed byte limit; no physical PowerShell claim.
- Actual 30s mixed rehearsal 30.093s, 12,212 responses, zero errors, 3 controlled restarts; final exact SQLite state. Not official 72h.
- 102/102 source gates, 141 exact distribution artifacts, exact post and 10 isolated installation profiles. 35 Windows PE cross and 29 actual ARM QEMU examples. 200 default-Node exact trap/exit runs.
- Fresh official RustSec advisory DB HEAD 55fbfd28e673c42dbf029e5ad0271f8b8c68d22f, 82 dependencies, zero known advisories and informational warnings. Offline yank status unchecked.
- Next: freeze candidate alpha.79 and start real representative continuous 72h soak; must restart official duration on interrupted host/harness or code changes. GitHub private main verified alpha.77 79b28aa4fbe9d554f2cd6de49598344c3f51e6ee; next scheduled push .82. No stable 1.0 certification yet.

See SECURITY.md, docs/security-review-alpha78.md and docs/snapshot-alpha78-finding.md.
