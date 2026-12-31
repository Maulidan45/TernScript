# TernDB MariaDB transactions (alpha.45)

See [the read example](../mariadb/README.md) for configuring the local TLS
database. Use a dedicated non-root role allowed to SELECT/INSERT into
the intended table. In addition to the normal target and certificate
grants, set `TERN_ALLOW_MARIA_WRITE=ledger` and declare
`database_mariadb_write = true` in the project manifest.

```tern
use std.db

db.maria_open("ledger")
db.maria_exec("START TRANSACTION")
print(db.maria_bind_int("INSERT INTO scores VALUES (?)", 31))
print(db.maria_query_int("SELECT value FROM scores WHERE value = ?", 31))
db.maria_exec("ROLLBACK")
```

The example prints 1 (one inserted row) and 31, then rolls back.
A compatible transactional table (InnoDB) is required; prepare a test
database where value 31 is absent before running. Do not run against a
valuable database. No implicit retry: if a network/commit failure occurs,
whether the server committed may be ambiguous. DDL causes implicit
commits under MariaDB and should not be treated as safely transactional.
