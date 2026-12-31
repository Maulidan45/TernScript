# TernDB Firestore cloud insert (alpha.48)

**Do not run against valuable data or an unauthorized project.** The
example placeholder must be replaced with your authorized test project
in source and manifest. Use a least-privileged IAM OAuth access token
as a protected file and enforce application-user authorization yourself
if called from a service account. See [cloud read](../firestore_cloud).

```tern
use std.db

db.firestore_cloud_open("your-project-id", "iam_oauth")
print(db.firestore_cloud_insert_int("scores", "newrecord", 31))
print(db.firestore_cloud_get_int("scores", "newrecord"))
```

Runtime `TERN_FIRESTORE_CLOUD_AUTH=iam_oauth`, matching manifest
`database_firestore_cloud_auth`, and independent manifest
`database_firestore_cloud_write=true` plus matching
`TERN_ALLOW_FIRESTORE_CLOUD_WRITE=your-project-id` are required.
Create-only insert returns 1 after confirmed matching result, duplicate
fails; no overwrite or automatic retry. Actual Firebase live validation
requires authorized test project; local controlled HTTPS tests only.
