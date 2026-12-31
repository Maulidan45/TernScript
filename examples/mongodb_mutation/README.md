# MongoDB conditional mutation and Bool

Alpha.49 introduces a narrow, atomic compare-and-swap API:

```tern
db.mongo_update_int("scores", "casdemo", 10, 20)
db.mongo_delete_int("scores", "casdemo", 20)
db.mongo_insert_bool("scores", "flagdemo", true)
print(db.mongo_get_bool("scores", "flagdemo"))
```

Only an exact BSON Int64/Bool scalar record with the literal ID and the
specified old value/type and two fields can match an update or deletion.
Return 1 if applied (compare succeeds even if the new value is the same),
0 if no match. A duplicate initial insert fails without overwriting.
Typed reads require exact type; `exists` recognizes valid Int64 or Bool
documents. No arbitrary selector, multi-update/delete or upsert. For
MongoDB this is a value comparison, not a revision counter: a change
away and back to the same value may match (ABA). Unknown commit outcome
fails-stop, no retry.

Use a **disposable local TLS fixture only** where casdemo and flagdemo
do not exist. Read example environment in ../mongodb, plus matching
`TERN_ALLOW_MONGO_WRITE=ledger` and `TERN_ALLOW_MONGO_DELETE=ledger`.
Manifest grants both write and delete. Database role must have actual
update/remove privilege. Do not use this sample on valuable data.
