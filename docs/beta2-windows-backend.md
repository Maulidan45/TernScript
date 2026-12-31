# Beta.2 Windows native backend candidate

Base source: private main beta.1 fdcc77c2a3fd38b07edd0c1062a66c688a0ceee9.
No WSL. Keep the existing lightweight core archive for computation, Text/List,
task and IO. HTTP or supported database effects select one separate fused
native Windows backend archive, never multiple Rust static libraries.

Initial port: bounded loopback HTTP route tables and bearer/TLS transport;
SQLite in-memory native bundled engine (existing authorizer, prepared
parameters, size and work bounds), and Redis native Rustls TLS client.
The new Windows private credential reader pins normal local drive paths,
rejects reparse points, streams and hard links, checks protected owner-only
parent/DACL and owner-only single ACE file, and denies write/delete sharing
while reading. Existing Linux credential rules remain unchanged.

The first Windows CI candidate tests real generated HTTP + SQLite in a single
process and a synthetic loopback TLS RESP2 Redis protocol fixture (not a real
Redis server certification). The native Windows Ctrl+C/Ctrl+Break handler is
scoped and does not replace other application handlers; until a native console
signal test passes, avoid claiming long-duration Windows graceful assurance.

Pending: persistent NTFS SQLite storage, Windows native PostgreSQL and
MySQL/MariaDB, MongoDB and Firebase/Firestore. These need verified native
client-library ABI, secure absolute DLL loading, certificate pinning, and
actual per-connector positive/negative protocol or service checks before
being enabled. Unsupported effects fail at check/build/run rather than
fall back to a weak runtime. Developer's request includes all these engines,
so the initial candidate is not a completed beta.2 release. No public bind,
external load or production assurance is implied.

The dist binaries copied from beta.1 are historical until rebuilt and
verified for beta.2. Do not distribute them as beta.2.

## Stage 2: Firestore emulator candidate

Adds explicit, lazy Windows x64 Firestore emulator transport via the official
libcurl 8.24.0 build 5, with exact archive SHA-256 checked in CI against
https://curl.se/windows/ and numerical C ABI checked using its headers. The
operator sets TERN_FIRESTORE_CURL_DLL to the absolute owner-only
libcurl-x64.dll path. This is optional; ordinary Windows core, HTTP, SQLite
memory and Redis executables do not need to install the curl driver. The DLL
and colocated DLLs are pinned under the protected owner-only directory,
loaded using restricted directory/System32 search flags, and the loaded
driver path is checked. Do not use arbitrary untrusted DLLs.
The native Windows REST fixture is local only and checks reads, conditional
writes/deletes, explicit grants, hard-link rejection and no redirects.
Windows cloud Firestore is still disabled until the native trust-store and
TLS behavior are verified. The existing Linux cloud path remains unchanged.
Neither stage 1 nor stage 2 is a release.

## Stage 3: PostgreSQL candidate

Adds Windows native libpq 17.x loading with the same private file policy, an
explicit ASCII CA path pinned against replacement, blocked PG* environment
overrides (case-insensitive on Windows), TCP loopback and verify-full TLS,
SCRAM-SHA-256 authentication required, client certificate auto-selection
disabled, Windows WSAPoll absolute I/O deadlines and prepared scalar/Text
queries with separate write grants. No new Linux behavior is intended. The
Windows 2025 CI job obtains the existing official runner image's PostgreSQL
17 binaries and tests a new isolated database, including real TLS,
least-privilege roles, bad credentials and a bounded slow query. It does not
use or change the image's existing PostgreSQL service. The native PG
candidate must pass before being released. Persistent SQLite, MariaDB/MySQL,
MongoDB and cloud Firestore still require native Windows verification.

## Stage 4: MariaDB 11.8.9 candidate

Optional Windows Connector/C 3.4.10 DLL on a pinned private path, Winsock
select with pointer-sized socket, checked Windows LLP64 MYSQL_BIND and
MYSQL_FIELD layout (the independent C static assertions compile against
official SHA-256 verified Windows package headers). The runtime preserves
strict TLS CA/IP/leaf fingerprint verification and separate write grants.
Native Windows CI must validate actual isolated MariaDB 11.8.9 with TLS,
read-only and writer roles and bounded queries. This is a MariaDB result only,
not a claim that MySQL server works; MySQL requires its own dialect and
real engine tests. No service installation or external database access.

## Stage 5: MongoDB candidate

Windows uses the exact C driver/BSON 1.30.4, two private DLLs and a native
hard-deadline process termination fallback. MongoDB TLS CA file is pinned
for the client lifetime and operator environment overrides are denied.
The official release source was verified with MongoDB's C driver PGP key,
SHA-256 e67010eeba1350ce59a0d4b94aefdf0e1944c26c6e118c24ce995c3de669626d.
The Windows driver must use OpenSSL, not Schannel: the latter's CA setup
writes to the machine trust store in 1.30.4. Native CI uses a verified
MongoDB 7.0.50 archive and isolated TLS/SCRAM database with synthetic seed.
No global cert-store mutation or real account connection. Windows runtime
and server integration need to pass before release.

## Stage 6: NTFS durable SQLite candidate

SQLite continues to use its bounded in-memory engine. The Windows store
pins normal local NTFS ancestors against renaming or deletion, requires the
operator's exact protected user-only directory, uses an exclusive file lock,
and creates a new explicit owner-only file. Snapshot format and checksum
validation are shared with Linux. Publication writes and flushes then atomically
renames the same open file by Windows handle, with non-replacement for a
missing prior entry and identity checking. Native CI tests restart, rollback,
lock denial, hardlink and corruption rejection, abrupt process termination,
and no unexpected temporary snapshots. Full sudden-power-loss durability is
not yet qualified. ReFS/UNC and reparse paths remain denied.

## Stage 7: Firebase cloud native Windows candidate

The same official curl Windows driver uses LibreSSL 4.4.1 and Windows
native CA verification for the fixed firestore.googleapis.com HTTPS target,
not a mutable CA file from PATH or the application directory. Peer/hostname
verification and TLS 1.2 minimum remain mandatory. Test-only local TLS
mapping verifies synthetic token modes, request/response shape, grants,
wrong CA and hostname denial, and rejects an uninstalled private test CA
via the native trust path. No real Google account, token or project is
accessed. Actual Windows TLS fixture must pass before release; cloud
service integration remains distinct.

## Stage 8: MySQL 8.4 native candidate

Select MySQL 8.4 explicitly via operator environment TERN_MARIA_ENGINE=mysql,
with the existing prepared db.maria_* connector surface. The version is
checked after TLS and the MySQL-specific session query limit is selected,
rather than emitting MariaDB-only SQL. Authentication is restricted to
caching_sha2_password, preloading the exact owner-only Windows plugin with
restricted DLL search; no cleartext or legacy auth fallback. The official
MySQL Community Windows ZIP 8.4.13.1 was verified against Oracle's published
PGP key fingerprint BCA43417C3B485DD128EC6D4B7B3B788A8D3785C and MD5;
SHA-256 b96b13299bd0e74deaf543ae77d7aea5dac57bfae24ae30902d8899912a43382.
Native CI tests a fresh, loopback-only database with TLS and synthetic
least-privilege users, real prepared queries and grant denial; this is not
a MySQL release claim until that gate passes.

## Stage 9/10: developer package and verified engine prerequisites

The **core** ZIP contains the Windows x64 compiler, core native archive,
offline installer, learning examples, licenses and workspace SBOM. The
**backend** ZIP additionally contains the fused native backend archive and
SQLite example. Both compile natively with pinned LLVM-mingw 19.1.7 via
TERN_CLANG; Rust/Cargo and WSL are not necessary to compile applications.
Compiled Windows applications do not need LLVM to execute.

External database servers and vendor DLLs are deliberately not bundled.
Install only the connector needed for a project, from a trusted verified
source, and set its documented absolute path. The DLL directory must satisfy
the protected owner-only policy and contain all required native dependencies.
Do not rely on ambient vendor SDK directories on PATH.

| Connector | Native Windows client prerequisite |
| --- | --- |
| SQLite memory / NTFS | Embedded runtime; no external driver |
| Redis | Embedded Rustls/RESP2 client; a reachable TLS Redis server |
| PostgreSQL 17 | TERN_PG_DLL: libpq.dll and its verified colocated dependencies |
| MariaDB 11.8.9 | TERN_MARIA_DLL: Connector/C 3.4.10 libmariadb.dll |
| MySQL 8.4 | Same Connector/C plus colocated caching_sha2_password.dll; TERN_MARIA_ENGINE=mysql |
| MongoDB 7.0 | TERN_MONGO_DLL: mongoc-1.0.dll and colocated bson-1.0.dll, OpenSSL dependencies from verified 1.30.4 driver build |
| Firestore / Firebase | TERN_FIRESTORE_CURL_DLL: verified libcurl-x64.dll 8.24.0; local emulator or explicitly granted cloud credentials |

The driver is loaded lazily and fails closed if the file, its ABI, its
private directory or required dependencies are missing or invalid. The
connector additionally requires explicit grants, correctly protected credentials,
TLS validation and an appropriate reachable engine. Database tests use only
isolated synthetic data, not a developer's existing server. A local Firebase
HTTPS fixture is not certification against a live Google Cloud project.

Stage 9 verified exact compiler and backend archive hashes across the
native Windows core job, installer ZIP, and independent database test jobs.
No public/private deployment or production-readiness claim is made here.
Stage 10 additionally enforces the MySQL prepared-operation absolute client
deadline of 2250 ms, shorter than its 2500 ms server timer; MariaDB's existing
three-second client bound remains unchanged.
