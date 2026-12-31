# TernDB MariaDB prepared driver (alpha.45)

```tern
use std.db

db.maria_open("ledger")
print(db.maria_query("SELECT CAST(SUM(value) AS SIGNED) FROM scores"))
print(db.maria_query("SELECT count(*) FROM scores"))
```

An operator-provided MariaDB local TLS database ledger, table
scores(value BIGINT) with values 18 and 42 returns 60 and 2.
Standalone native Linux x86-64 only; requires exact MariaDB Connector/C
3.4.10 system libmariadb.so.3, loaded only when selected. The official
Debian MariaDB server 11.8.9 is the test server; this is **not** a claim
that another MySQL server has been tested.

Independent manifest database_mariadb = "ledger" plus operator grants:

```bash
export TERN_ALLOW_MARIA=ledger
export TERN_MARIA_PORT=3306
export TERN_MARIA_USER=tern_app
export TERN_MARIA_PASSWORD_FILE=/absolute/private/password
export TERN_MARIA_CA_FILE=/absolute/private/ca.pem
export TERN_MARIA_CERT_FILE=/absolute/private/server-leaf.pem
ternscript run examples/mariadb/main.tern
```

If your TLS server has a different port, use that instead. On the server
bind only local TCP, enable TLS with verified certificate SAN IP
127.0.0.1, require secure transport, and a restricted non-root SELECT
account on the intended database/table. Keep the password, CA and expected server leaf certificate
as regular single-link files 0600 under a canonical private 0700
directory owned by the process user. No symlink/hardlink, ambient
MYSQL*/MARIADB* connection settings, arbitrary host, connection string,
or secret in code. The public expected server leaf certificate (optionally
with intermediates following it) is independently verified against the
private CA for IP 127.0.0.1, then pinned by SHA-256 on the actual connection.
Connector/C TLS verification status must also be zero before application SQL.
Replace the expected leaf file deliberately when rotating the certificate.
Application SQL must be a literal 1–8192 bytes.

All query and command APIs now use the real Connector/C prepared
statement protocol, even zero-parameter SQL. Use literal SQL and a
single native Int parameter (`?`, not string interpolation):

```tern
print(db.maria_query_int("SELECT value FROM scores WHERE value = ?", 18))
```

The query surface is restricted to an ordinary SELECT literal (no
leading comments, CTEs or result-bearing DML such as INSERT RETURNING).
The scalar query must return exactly one non-null integer field, with
signed 64-bit range and type checks. CAST decimal results explicitly.
Separate `maria_exec(sql)` and `maria_bind_int(sql, value)` return a
nonnegative affected-row count and require
`database_mariadb_write = true` plus `TERN_ALLOW_MARIA_WRITE=ledger`.
The prepared parameter count and command/query field-count shape are
checked before execution and again after execution. Explicit
transactions are shown in [the write example](../mariadb_write).
Use trusted SQL and least-privileged database roles; stored routines and
SQL can have side effects, so this is not an arbitrary SQL sandbox.
No HTTP/async, mixed runtimes, remote host, multi-statement SQL, arbitrary
dynamic SQL or generalized result rows. Generic TERN-R0304/exit 72,
no native error details/credentials printed, no retry. Absolute 3-second
nonblocking start/continue polling deadline per connect or entire prepared
operation (prepare, bind, execute, fetch, close); fixed server statement
timeout, local infile disabled, no reconnect. Connector/C may buffer
server packets and do CPU work inside library calls, not a hard RSS/CPU
sandbox. An error after the server executes a write may be ambiguous.

Runtime is a separate optional libtern_mariadb.a and does not require
MariaDB server or system database library to build other apps. The
server and system library are operator installed, not bundled.

The exact Connector/C ABI is restricted to 3.4.10 Linux x86-64,
verified against official Debian libmariadb-dev headers of MariaDB
11.8.9 (SHA256
cd404871abb92e5f984b5ff621be086880668f0a11db4f1d0c4e829ccb29a651).
MYSQL_FIELD type/flags offsets 112/100 and MYSQL_BIND size 112,
alignment 8 and binding offsets independently probed from the
matching C header. No guessed ABI across versions/platforms.

References:
- https://mariadb.com/docs/server/reference/product-development/mariadb-internals/using-mariadb-with-your-programs-api/non-blocking-client-library/non-blocking-api-reference
- https://mariadb.com/docs/connectors/mariadb-connector-c/api-functions/mysql_optionsv
- https://packages.debian.org/trixie/amd64/libmariadb-dev/download
