# Alpha.78 internal security review

This is an internal code and application review, not an independent external
audit or a certification for public/hostile multi-tenant traffic. The initial
deployment profile is local Linux x86-64 single operator and separate scoped
native TLS endpoints. Other physical platforms remain unverified.

| Review boundary | Observed control / finding | Status |
|---|---|---|
| Embedded HTTP | Bounded request headers/body, exact HTTP/1.1 framing, case-insensitive duplicate header rejection, no transfer encoding/upgrade, strict local Host/Origin/Sec-Fetch-Site, CSP/no arbitrary static paths. Immutable bytes only, same dispatcher admission. | Existing .77 real adversarial 74 checks; exact .78 tests passed. |
| Scoped TLS API | Maintained Rustls provider, explicit TLS/auth users grant, anchored private owner-only regular credentials, constant-time bearer matching and server-selected principal. Named route scopes before body consumption, serial callbacks, explicit handler fuel and user/global rates. | Existing .77 scoped authorization and tenant workspace tests; exact .78 rerun passed. |
| TernDB prepared SQL | Runtime uses SQLite defensive config, trusted_schema OFF, disabled triggers/views and authorizer, prepared static SQL and bounded size/time/variables. | Existing runtime source and SQL tests; no arbitrary remote DB or public embedded claim. |
| Snapshot wrapper | Rehashed corrupted page-one kind/count was accepted by previous offline restore format test but runtime full open correctly rejected status72. No unauthorized read or write observed. | Candidate rejects obvious noncanonical header and page-one schema envelope before file publication, accurately labels checksum/format versus full SQLite check at open. New negative and positive multi-page tests. |
| Versioned install | Whole ZIP trusted digest, exact manifest, bounded member paths/modes/size, no overwrite, owner-root, compiler startup. | Linux actual historical proof; Windows PowerShell preview actual-byte-bounds hardening, no physical execution claim. |
| Dependency advisory check | Fresh official RustSec HEAD cloned and pinned; 82 lock records, zero known advisories/informational warnings. | Offline yank status unchecked; no universal vulnerability-free claim. |
| Compiler ownership and permissions | Existing typed/effect/affine/borrow/rejection suite, bounded tasks and capability checks. | Existing integrated regression; trusted programs only, not OS sandbox or untrusted source execution. |

## Explicit residual risks

- A malicious local process acting as the same user is outside the embedded
  single-operator browser trust boundary. Public deployment and authenticated
  embedded frontend mode remain unsupported; do not put embedded UI on a
  public reverse proxy. Separate TLS/scoped APIs do not address this gap.
- Slow or resource-intensive clients/handlers can consume the bounded
  transport slots; local rate/fuel and memory bounds are not a distributed
  DoS or OS isolation guarantee.
- SQLite snapshot SHA256 proves byte consistency only when expected hash is
  trusted. It is not a signature. Page-one envelope prevalidation is not
  the full SQLite integrity check, which runs at open. No overwrite of
  existing restore destination; trusted backups only.
- Dependencies/system LLVM/glibc/OpenSSL/toolchain, browser host and OS
  platform security remain in operational scope. No independent human
  penetration test, broad public application deployment, physical Windows or
  mobile certification is represented by these tests.
- The official frozen 72-hour representative soak has not started. A failed
  or interrupted run cannot be counted as completed.

See SECURITY.md for the release boundary and snapshot-alpha78-finding.md
for reproducible before/fix evidence. Exact internal regression and application evidence: docs/alpha78-gate5-verification.md.
