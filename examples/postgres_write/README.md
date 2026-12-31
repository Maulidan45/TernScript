# TernDB PostgreSQL commands (alpha.44)

```tern
use std.db

db.pg_open("ledger")
assert(db.pg_exec("BEGIN") == 0)
print(db.pg_bind_int("INSERT INTO scores(value) VALUES ($1::bigint)", 25))
print(db.pg_query("SELECT CAST(sum(value) AS bigint) FROM scores"))
assert(db.pg_exec("COMMIT") == 0)
```

Native standalone command support retains PostgreSQL's extended prepared
single-statement protocol. pg_exec takes literal SQL; pg_bind_int binds
one signed 64-bit value **separately**, not by concatenation into SQL.
Both require an additional manifest boolean database_postgres_write=true
and operator grant TERN_ALLOW_PG_WRITE=ledger, beyond the existing
database_postgres and TERN_ALLOW_PG profile. Configure a restricted
writer account (only SELECT/INSERT/UPDATE/DELETE on the intended table)
with the same private TLS credential file setup in examples/postgres.

Returns nonnegative affected-row count; commands that have no count
return 0 (e.g. BEGIN, COMMIT, ROLLBACK). Exactly one command completion,
no result rows or COPY stream. Failure exits 72 with generic diagnostic,
closes the connection, and does not automatically retry. In an open
transaction a server error or connection close rolls back uncommitted
work. A network or result-shape failure on an already committed
statement can be ambiguous; do not assume the write did not occur.

SQL is trusted literal application source; even a scalar query can have
side effects if a role is allowed to call writing functions. The
additional command grant is not a SQL read-only sandbox. Operator
least-privilege database grants are essential. HTTP/async/mixed SQL
runtime and remote hosts are not yet supported.
