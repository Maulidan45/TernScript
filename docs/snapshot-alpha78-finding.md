# Internal draft: snapshot wrapper boundary

On the actual alpha.77 candidate, a generated 12,288-byte SQLite TernDB snapshot
(page count 3, 4096-byte pages, UTF-8, schema format 4) was resealed with a valid
outer SHA256 after mutating either the page-one b-tree page type or header
page count. The offline restore returned success because its checksum/header
validation was minimal. The actual database runtime then rejected both stores
with status72 during integrity/schema validation (fail closed). No unauthorized
data access or runtime execution was observed. This is misleading pre-publication
validation, not an authentication bypass.

Draft fix keeps the compiler lightweight: reject noncanonical generated header
fields, inconsistent count, invalid schema b-tree page type/content bounds,
invalid/duplicate page-one cell pointers, and rehashed malformed envelope
before publishing; accurately label restore as snapshot SHA256/format only,
with full SQLite quick_check and reserved schema verification on open.
A standalone Rust draft verifier using existing sha2 verified a real valid
TernDB snapshot and rejected four rehashed invalid headers/b-tree envelopes.
Integrate actual shared source and 4 new strict CLI denial tests only after
alpha.77 exact release/push; full affected and workspace regression required.
This does not authenticate an untrusted snapshot; SHA256 must be obtained
from a trusted source. Full SQLite corruption checks still happen at open.
