# Security policy

## Supported release scope

TernScript 1.0.0 is a scoped developer release for trusted programs. The
native loopback development profile is not a public multi-tenant server or
an operating-system sandbox. The separate bounded bearer/TLS profile and
gateway require explicit configuration and operator grants; applications
must implement their own authorization and isolation as appropriate.

The internal review checked explicit capabilities, bounded request parsing,
TLS, local authentication and database transactions, signed package
verification and installer integrity. RustSec checks found no matching
known advisories for the audited Cargo.lock. This does not guarantee
vulnerability-free software or cover all external/native dependencies.
Windows warm setup passed on physical hardware; the full cold download
path is not independently qualified. Windows setup is unsigned; a SHA-256
digest verifies bytes against a trusted reference, not publisher identity.

For suspected vulnerabilities, **do not post exploitable details, real tokens,
private paths, customer data, or access credentials in a public issue**.
Use the repository's private vulnerability-reporting channel if enabled.
Until that channel is configured, request a private reporting route from
the maintainer using a normal issue without sensitive details.

Include the release version, affected platform, a synthetic minimal
reproduction, and the expected/actual behavior in the private report.
Ordinary non-security bugs can be reported publicly. Never test a live
third-party service without authorization.
