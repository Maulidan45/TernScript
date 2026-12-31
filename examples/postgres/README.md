# TernDB PostgreSQL scalar query

Linux native alpha.41 requires system libpq.so.5 and an existing **local**
PostgreSQL server with TLS, certificate valid for localhost, SCRAM password
authentication, database ledger and a restricted login role with only SELECT
on public.scores(value bigint). Provision those using the database's
administration tools. Do not use an owner or superuser role.

Application code and its grant are in main.tern and ternscript.toml. The
operator, not application code, supplies credentials. Put the password
(single printable non-space ASCII value, up to 1024 bytes, optional final
newline) and trusted CA certificate (PEM, up to 64 KiB) in regular files
owned by the current user, mode 0600, within a canonical absolute directory
owned by the same user, mode 0700. No symlinks or hardlinks.

```bash
export TERN_ALLOW_PG=ledger
export TERN_PG_PORT=5432
export TERN_PG_USER=tern_app
export TERN_PG_PASSWORD_FILE=/absolute/private/directory/password
export TERN_PG_CA_FILE=/absolute/private/directory/ca.pem
ternscript run examples/postgres/main.tern
```

If scores contains 18 and 42, outputs 2 and 1. Change the configured port to
the actual server port. Clear any ambient PG* connection environment
variables before running. Keep secrets out of shell history, source and logs.

- pg_open returns 0; one connection per synchronous native thread.
- pg_query takes literal SQL; pg_query_int binds one signed 64-bit integer.
  Use PostgreSQL $1::bigint (rather than SQLite ?).
- Exactly one non-null integer column and row; no multi-statement string.
  Failed operations terminate with TERN-R0302 and generic diagnostics.
- No SQL write API, pooling, HTTP handler, async, SQLite mix or remote
  hosts in this alpha. **A scalar query can still have side effects** if SQL
  permits it, e.g. a function. Use a trusted server and SQL, a SELECT-only
  account, and database-side limits. Not an OS or SQL sandbox.
- Connect and query I/O polling uses a 3-second monotonic deadline; server
  statement timeout 2.5 seconds, lock timeout 1 second. libpq/TLS and
  nonblocking protocol parsing are not hard CPU/RSS preemption.
- CA read via checked open file descriptor; operator library and files
  must not be modified by a same-UID adversary during execution.

Run the local real integration test as a non-root user with explicit
TERN_PG_BIN and TERN_PG_SHARE pointing to PostgreSQL 17 bin/share, after
building TernScript. It creates and removes an ephemeral test cluster only.

Reference: [libpq connection parameters](https://www.postgresql.org/docs/17/libpq-connect.html)
and [single-row results](https://www.postgresql.org/docs/17/libpq-single-row-mode.html).
