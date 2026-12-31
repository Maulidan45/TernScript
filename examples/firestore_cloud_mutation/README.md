# Firestore cloud conditional mutation and Bool

Build-only placeholder example, **do not run against a valuable or
unauthorized real project**. Fixed cloud HTTPS mode and IAM OAuth token
file, as described in ../firestore_cloud. This transport and
precondition wire behavior are tested with a controlled local HTTPS
fixture and real local Firestore emulator, not actual Google service
authentication. Replace the project only for an authorized test
environment and enforce app-user authorization independently in IAM mode.

Conditional mutation semantics match ../firestore_mutation.
Requires matching TERN_ALLOW_FIRESTORE_CLOUD_WRITE and
TERN_ALLOW_FIRESTORE_CLOUD_DELETE plus corresponding separate manifest
grants. The example creates, changes, then deletes only two test IDs.
No overwrite of an existing record on insert.
