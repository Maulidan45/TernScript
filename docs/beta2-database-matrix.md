# Beta.2 native Windows database verification matrix

Working evidence, 2026-12-30 19:35 WIB. This is not release certification.
Linux has earlier integration evidence in the alpha milestone documentation;
the current candidate must retain that behavior.

| Engine / scope | Windows code | Windows native execution | Real engine / service |
| --- | --- | --- | --- |
| SQLite memory | Fused native bundled build passed | 34 native HTTP/SQLite/Redis wire checks passed on 3b2fdb3 | Actual embedded SQLite engine verified |
| SQLite durable store | NTFS snapshot cross-Clippy passed | 57 native Windows NTFS checks passed on 3b2fdb3 | Real restart/transaction/rollback/integrity/exclusion; not sudden power-loss qualification |
| Redis | Fused native Rustls build passed | TLS RESP2 fixture passed within 34 native checks | 119 real Redis 7.2.17 TLS/ACL/namespace/deadline checks passed on native Linux; Windows client fixture only |
| Firestore local emulator | Fused native libcurl driver ABI candidate | 22 native REST protocol/ACL/CAS checks; 15 fixture requests passed on 3b2fdb3 | 228 real Firestore 1.19.8 REST/rules/CAS/security checks and 14 focused cross-platform harness checks passed on Linux; 14 real official emulator native Windows checks passed stage9 6ae4814 |
| Firebase / Firestore cloud | Native trust code cross-Clippy passed | 67 actual Windows TLS1.2/1.3 HTTPS fixture checks; 49 authenticated requests on 3b2fdb3 | Synthetic tokens and local endpoint, no live cloud certification |
| PostgreSQL 17 | Cross-Clippy passed; isolated Windows integration candidate pushed | 69 real Windows PostgreSQL17 TLS/SCRAM, query/grant/deadline checks passed stage9 6ae4814 | PostgreSQL 17.12 real Linux installed package 117 checks; Windows real PG17 verified |
| MariaDB 11.8.9 | Connector/C 3.4.10 LLP64 C static assertions and cross-Clippy passed | 71 real native MariaDB TLS/prepared query/grant/bounds checks passed on 3b2fdb3 | Real MariaDB 11.8.9 verified stage9; installed Linux 191 regression checks |
| MySQL | MySQL 8.4 explicit engine, caching SHA2 auth and session dialect cross-Clippy passed | Stage9 real MySQL 8.4 connection/CRUD succeeded but interrupted SLEEP returned successful scalar; stage10 client prepared-operation deadline 2250ms before server timer 2500ms | Linux real MySQL 8.4.13 72 tests passed with stage10 archive, old failure reproduced; Windows recheck pending |
| MongoDB | C Driver 1.30.4 candidate cross-Clippy passed | Runner OpenSSL development headers missing; pinned 3.5 LTS native build added | Linux installed package real MongoDB 7.0.50 passed 195 tests; Windows stage9 official OpenSSL3.5.10 and C Driver1.30.4 build + native ABI passed; local certificate setup stopped because install_sw omits openssl.cnf; stage10 explicit isolated config added, genuine Windows engine test still pending |

A protocol fixture is not a real engine result. Main remains beta.1 until the
requested beta.2 scope is verified and release packaging passes. Avoid paid
or shared database services; use isolated loopback engines and synthetic data.

The native Windows database matrix uses the exact compiler and fused runtime built by the core job. All inputs are committed-byte-checked and artifact SHA256/source-commit verified. PostgreSQL, MariaDB/MySQL, and MongoDB jobs run independently; failure does not certify or skip another engine. Package installation gates do not certify external databases.

Stage10 Redis synthetic test CA explicitly includes certificate-signing and CRL key usage for Python 3.13 strict verification. The MySQL client deadline is bounded independently of server response, with a shorter limit than the server query timer to reject interrupted scalar results. MariaDB retains its existing 3-second client deadline.
