# TernDB MongoDB insert (alpha.46)

Configure the same TLS environment as [MongoDB reader](../mongodb/README.md),
but use a dedicated writer role and add `TERN_ALLOW_MONGO_WRITE=ledger`.
The manifest separately declares the write capability.

```tern
use std.db

db.mongo_open("ledger")
print(db.mongo_insert_int("scores", "newrecord", 31))
print(db.mongo_get_int("scores", "newrecord"))
```

On a test collection where newrecord does not exist, prints 1 and 31.
The second execution fails on duplicate key instead of overwriting data.
No retry on write uncertainty.
