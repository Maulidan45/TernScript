# TernDB MongoDB scalar document profile (alpha.46)

```tern
use std.db

db.mongo_open("ledger")
print(db.mongo_get_int("scores", "probe"))
print(db.mongo_exists("scores", "missing"))
```

This is a real standalone native Linux x86-64 connector for a restricted
MongoDB document shape: exactly `{_id: <string>, value: <BSON Int64>}`.
Database, collection and document key are literal ASCII identifiers of
1–63 bytes (alphabetic initial, alphanumeric, underscore, hyphen).
No arbitrary BSON/query strings, filters, dynamic host or URI.
`mongo_get_int` returns the signed64 value, fails if not found or invalid.
`mongo_exists` returns 1 for an exact valid record, 0 if missing, fails
on malformed or incompatible documents. `mongo_insert_int` inserts a
new record and returns 1 only on acknowledged success, refusing duplicate
IDs; never replaces existing data. See [write example](../mongodb_write).

Requires system `libmongoc-1.0.so.0` and libbson exact official version
1.30.4, dynamically loaded at runtime. Test server MongoDB 7.0.50.
No MongoDB 8.x compatibility claim (8.0.40 could not start in this environment).
Server and C driver are not shipped inside the application or compiler.
Use a dedicated non-root database-specific reader, or a restricted writer
role for inserts. Configure server on loopback TLS with a CA-signed
certificate containing IP SAN 127.0.0.1, require TLS and SCRAM-SHA-256.
The `ledger` authentication database must contain the chosen restricted user.
Provide a private 0700 directory containing regular single-link
0600 password and CA PEM files owned by the process user. Example:

```bash
export TERN_ALLOW_MONGO=ledger
export TERN_MONGO_PORT=27017
export TERN_MONGO_USER=tern_smoke_reader
export TERN_MONGO_PASSWORD_FILE=/absolute/private/password
export TERN_MONGO_CA_FILE=/absolute/private/ca.pem
ternscript run examples/mongodb/main.tern
```

Set manifest `database_mongodb = "ledger"`. Write capability also requires
`database_mongodb_write = true` and `TERN_ALLOW_MONGO_WRITE=ledger`.
The URI is internal with fixed loopback IP, strict CA/IP certificate
verification, direct connection, SCRAM-SHA-256, w=1, no automatic retry.
Password is provided to the official driver without constructing a
credential URI. The driver's own retained credential memory is not
claimed to be zeroized; the application input buffer is zeroized.
Ambient MONGOC_/MONGODB_, unsafe SSL/OpenSSL configuration denied,
no driver diagnostic or credentials printed. Operator-provided system
libraries and server are trusted.

A maximum 3-second end-to-end application operation watchdog terminates
the standalone process with exit 72, including if a C call stalls; in
a hard timeout no diagnostic is guaranteed. Normal failures print
generic TERN-R0305. The driver has per-phase socket/connection deadlines
and maxTimeMS on reads; not a hard memory or remote server CPU bound.
A write response timeout may mean that a server already committed: never
implicitly retry. The singleton client/driver lives until process exit
(OS closes sockets); per-operation BSON, collection and cursor handles
are cleaned up. No remote host, HTTP/task callbacks, other runtimes,
transactions, update/delete, generalized document queries or Firebase
production support yet.
