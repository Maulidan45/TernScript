# Alpha.64 lockfile audit — remediation required

Official RustSec cargo-audit 0.23.0, release archive SHA-256 verified against GitHub release metadata.
Lockfile scan 2026-12-29 UTC: 94 components, 1709 advisories; advisory DB commit 68db7fdd9c65f5d46021dca513da4ed7bc3771a7.
Exit 1: four vulnerability advisories and one unmaintained warning. Yanked-crate lookup excluded. This is not an independent audit or proof that every listed path is reachable in TernScript.

| Dependency | Version | Advisory | Patched |
| --- | --- | --- | --- |
| libsqlite3-sys | 0.30.1 | [RUSTSEC-2026-0459](https://rustsec.org/advisories/RUSTSEC-2026-0459.html) | >=0.39.0 |
| serde_json | 1.0.143 | [RUSTSEC-2026-0649](https://rustsec.org/advisories/RUSTSEC-2026-0649.html) | >=1.0.157 |
| serde_json | 1.0.143 | [RUSTSEC-2026-0650](https://rustsec.org/advisories/RUSTSEC-2026-0650.html) | >=1.0.157 |
| serde_json | 1.0.143 | [RUSTSEC-2026-0659](https://rustsec.org/advisories/RUSTSEC-2026-0659.html) | >=1.0.156 |

Unmaintained warning: rustls-pemfile 2.2.0 [RUSTSEC-2025-0134](https://rustsec.org/advisories/RUSTSEC-2025-0134.html); migrate to rustls-pki-types PemObject.
SQLite advisory concerns opening an untrusted database alongside an incompatible WAL; TernDB normally uses private memory/snapshot paths rather than raw WAL files. serde_json advisories concern particular input/typed parsing modes. Presence still blocks a clean dependency gate until patched.
Do not expose alpha builds to untrusted/public traffic. Remediate pin upgrades, re-vendor and run full target regression plus a fresh RustSec scan before production. The 72h final-candidate gate and independent audit are still open.
