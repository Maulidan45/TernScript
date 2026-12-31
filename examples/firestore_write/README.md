# TernDB Firestore emulator insert (alpha.47)

Set the read example's loopback demo emulator configuration, plus
`TERN_ALLOW_FIRESTORE_WRITE=demo-ternscript` and the independent
`database_firestore_emulator_write = true` manifest grant.

```tern
use std.db

db.firestore_open("demo-ternscript")
print(db.firestore_insert_int("scores", "newrecord", 31))
print(db.firestore_get_int("scores", "newrecord"))
```

On an isolated test collection with no document named newrecord,
prints 1 followed by 31. Rerunning fails on duplicate document ID,
without replacing the record. Emulator-only admin bypass; never use
valuable data or a real Firebase project. See [read example](../firestore/README.md).
