# TernDB Firestore local emulator (alpha.47)

```tern
use std.db

db.firestore_open("demo-ternscript")
print(db.firestore_get_int("scores", "probe"))
print(db.firestore_exists("scores", "missing"))
```

**Development / emulator only.** Uses the official local Firebase Cloud
Firestore emulator 1.19.8 via real REST requests at a fixed loopback
address. It is not a production Firebase connector and never falls back
to a live Firebase service. Only lowercase `demo-*` project IDs
6–30 characters, (default) database and literal collection/key
identifiers of 1–63 ASCII characters are supported. An exact document
with only `fields.value.integerValue` as canonical signed64 decimal
string is accepted, with expected resource name and timestamp metadata.
Missing valid document: `exists=0`; existing valid document: `exists=1`;
malformed, invalid or incompatible records fail (exit 72).
`firestore_get_int` fails for a missing record.
`firestore_insert_int` creates a new document and returns 1 if confirmed;
duplicate insert fails rather than replacing. See [write example](../firestore_write).

Requires a system `libcurl.so.4` exact verified version 8.14.1 (Linux
x86-64). Lazy-loaded only by this optional native runtime; the emulator,
Java, system curl and dependencies are not embedded in the app.
Start your official emulator bound to 127.0.0.1 and an isolated demo
project with single-project mode (see
[Firebase documentation](https://firebase.google.com/docs/emulator-suite/connect_firestore)).
No actual Firebase account or production credentials are needed.

```bash
export TERN_FIRESTORE_EMULATOR=1
export TERN_ALLOW_FIRESTORE_EMULATOR=demo-ternscript
export TERN_FIRESTORE_PORT=8080
ternscript run examples/firestore/main.tern
```

Manifest: `database_firestore_emulator = "demo-ternscript"`.
The open function validates local configuration and initializes the
transport; I/O happens on the first read or insert. For a write, also
declare `database_firestore_emulator_write = true` and set
`TERN_ALLOW_FIRESTORE_WRITE=demo-ternscript`. The emitter always uses
`Authorization: Bearer owner`, a special **emulator-only admin bypass**.
It is not a production token and deliberately bypasses emulator rules.
Do not expose this emulator or use valuable data in it; no rules-based
per-user authorization claim. Firestore itself denies ordinary
unauthenticated requests when rules require it, independently tested.

Fixed numeric loopback URL, HTTP-only protocol, no proxy/netrc, redirects
disabled, no client credential input or live service fallback.
One-second connect and three-second total libcurl transfer limits; bound
body 8 KiB and headers 16 KiB, strict JSON including duplicate keys and
resource validation. Generic TERN-R0306/72; server errors not printed.
No implicit write retry: if the response was lost the write outcome may
be ambiguous. System library trusted; not a hard process RSS sandbox.

## Production limitations
The official [Firestore REST authentication documentation](https://firebase.google.com/docs/firestore/use-rest-api)
distinguishes Firebase Authentication ID tokens, evaluated against
Security Rules, from service-account Google OAuth access tokens, evaluated
against IAM instead. A backend using a service account must also enforce
application-user permissions itself. Neither auth mode is implemented
here. Official emulator differences include transaction behavior,
compound indexes and limits; passing these tests is not production
authorization/query validation. Production HTTPS/OAuth must use a
separate explicit mode and authorized test project, never emulator
credentials or fallback.
