# Next milestone: safe narrow document updates and deletes

Proposed design after alpha.48. Not implemented in alpha.48.

- Keep literal profile, collection and key and exact scalar documents.
  Explicit update/delete only; no blanket collection operations.
  Prefer an expected old Int64 value for compare-and-swap to prevent
  accidental concurrent overwrite. Independent delete effect, manifest
  and matching operator grant in addition to write capability.
- Firestore REST PATCH with updateMask.fieldPaths=value and exact
  currentDocument.updateTime from a validated strict GET. Reject absent
  or malformed record or mismatched expected old value. Require canonical
  UTC timestamp shape, percent encode precondition query value; PATCH
  must not upsert. DELETE with same updateTime precondition; accept only
  exact successful empty JSON object when API indicates success. No
  ambiguous-write retry. Synthetic isolated demo emulator test, include
  explicit stale precondition failure and confirm record unchanged.
  Cloud transport can share verified wire/precondition construction with
  test-only HTTPS fixture, but live Google auth/data tests still pending.
- MongoDB C driver: inspect exact pinned header/API and build safe
  BSON filter selecting only literal _id, strict expected BSON Int64
  value/type, and one acknowledged update/delete; no upsert/replace/multi.
  Verify response affected counts and result with actual loopback TLS
  fixture, wrong expected value, missing record, read-only role, no
  delete grant, no retry, unrelated records preserved. Ensure schema
  safety and explicit semantics if external writers add fields.
- PostgreSQL/MariaDB already have prepared Int commands; wider typed
  bindings or multi-row materialization should be actual coherent
  follow-up with memory bounds. Keep existing storage guardrails.
- Add useful type support (small Bool or Text scope) only when its
  semantics/ownership and isolated build/runtime tests are verified.
  Group work rather than label unsupported features complete.
- References:
  https://firebase.google.com/docs/firestore/reference/rest/v1/projects.databases.documents/patch
  https://docs.cloud.google.com/firestore/docs/reference/rest/v1/projects.databases.documents/delete
  https://docs.cloud.google.com/firestore/docs/reference/rest/v1/projects.databases.documents

## Actual experimental result and implementation
The pinned emulator 1.19.8 rejected a PATCH with correct URL
currentDocument.updateTime as mismatched required version 0 (direct
synthetic test). Official documents:commit with exactly one write and
currentDocument.updateTime in the JSON body successfully updated 17 to
19, denied replay of the old timestamp, denied stale delete, accepted
the correct timestamp delete, then returned 404. Alpha.49 therefore
uses single-write Commit for both update and delete, not query-string
precondition or unsafe exists-only fallback.
https://firebase.google.com/docs/firestore/reference/rest/v1/projects.databases.documents/commit
https://docs.cloud.google.com/firestore/docs/reference/rest/v1/WriteResult
https://docs.cloud.google.com/firestore/docs/reference/rest/v1/Write
