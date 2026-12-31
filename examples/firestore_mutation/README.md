# Firestore emulator conditional mutation and Bool

Alpha.49 adds conditional update/delete for exact scalar documents.
Pass expected old value before new value:

```tern
db.firestore_update_int("scores", "casdemo", 10, 20)
db.firestore_delete_int("scores", "casdemo", 20)
db.firestore_insert_bool("scores", "flagdemo", true)
print(db.firestore_get_bool("scores", "flagdemo"))
```

Return 1 for acknowledged compare-and-swap, 0 for missing, value/type
mismatch, or stale documented precondition failure. A strict GET
validates the exact document and its UTC updateTime. One-write Commit uses an update mask of value and matching updateTime;
conditional delete also uses matching updateTime in the Commit body. No create-on-update, broad selector or unbounded result.
Unsupported/malformed document fails rather than modifies unrelated
fields. Typed reads return exact Int or Bool, exists recognizes both.
Read+conditional write share the 3-second HTTP budget, no retry.

Use only a disposable local demo emulator where example IDs are absent,
with profile environment in ../firestore, matching
`TERN_ALLOW_FIRESTORE_WRITE=demo-ternscript` and
`TERN_ALLOW_FIRESTORE_DELETE=demo-ternscript`. Separate manifest
delete grant required. Emulator owner bypass is not production auth.
