# MariaDB local test feasibility (not a TernDB driver yet)
During alpha.43 regression, independently prepared the next SQL milestone:
official Debian MariaDB 11.8.9 packages downloaded, verified against official
package SHA-256, and extracted in a rootless scratch directory. No global
package install, no external database or user VPS.
- mariadb-server-core 11.8.9+ds-0+deb13u1, 0d14ff7db4b97ba76ece9e1531f509ce9d82d7c8eba6c56bcb569d87d0481654
- mariadb-server same version, 0995f9607243a5ef203a95446ab86b9b6306c9fdee63b25c9645e75be5905f3b
- mariadb-client-core same version, 33a191b771d7f0e85882dc2f4adabc57799fd7cec3b315ad4bd562e49cb0a11c
- liburing2 2.9-1, 4b589c00c7a51172aace2cb2fb3d3ff32daf86c644023126dcfcaa840cc941ea
- libaio1t64 0.3.113-8+b1, 490c8a2d116001a5f3b0a6d7a7aabf6a7b629366590dc5c3f75b078e931dd129

Actual local bootstrap initialized a 55 MB temporary datadir. The native
server's Unix socket was denied by the test environment; version-pinned
MariaDB source documents that empty socket path disables that listener.
Reconfigured supported --socket="" and fixed loopback TCP only,
required secure transport, generated ephemeral trusted CA and localhost
certificate, synthetic restricted SELECT-only user/password in private file.
Actual MariaDB CLI --ssl-verify-server-cert, TLS connection:
```
11.8.9-MariaDB-0+deb13u1 from Debian    60
Ssl_cipher    TLS_AES_256_GCM_SHA384
```
The value is sum of synthetic 18 and 42, not a TernScript connector test.
Stopped server and removed exact synthetic test directory. This readies next
database milestone, not a claim that TernDB MariaDB/MySQL works.
Official sources:
https://packages.debian.org/trixie/amd64/mariadb-server-core/download
https://packages.debian.org/trixie/amd64/mariadb-server/download
https://packages.debian.org/trixie/amd64/mariadb-client-core/download
https://packages.debian.org/trixie/amd64/liburing2/download
https://packages.debian.org/en/trixie/amd64/libaio1t64/download
https://raw.githubusercontent.com/MariaDB/server/mariadb-11.8.9/sql/mysqld.cc
