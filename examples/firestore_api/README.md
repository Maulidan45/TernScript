# Firestore + TernWeb: authenticated local read API

A native TernScript backend using an isolated **demo Firestore emulator**.
It does not connect to a real Firebase project. Only local synthetic test
data is supported by this integration. The emulator and pinned libcurl
8.14.1 are separately installed dependencies, not included in this program.

The compiler requires three existing/explicit permissions: the demo project,
the authenticated loopback listener, and the new
`database_firestore_emulator_http_read=true` opt-in. Open once before
listening; only nonfatal reads are allowed in server callbacks.

```tern
fn read_score(id:Int)->Result<Int,Int> {
    return db.firestore_try_get_int("scores","first")
}
```

The API uses typed JSON results: `{"ok":42}` for success, `{"err":1}`
for missing documents, `{"err":2}` for malformed data or unavailable DB.
Application results are HTTP 200; no/wrong bearer is HTTP 401. The server
does not expose database errors or operator credentials. A DB request has
a 3-second transfer deadline; each callback remains serial, not an async DB
connection pool. All listeners must be authenticated and loopback-only.
Write/delete use the standalone driver only and are forbidden in this
mixed program. Collection and key must be static ASCII literals.

Build on Linux with the compiler and optional combined Firestore + HTTP archive (`libtern_firestore_web.a`):

```sh
ternscript build examples/firestore_api/main.tern --profile size -o firestore-api
```

Follow the standalone Firestore example to start an isolated local emulator
and populate synthetic `scores/first` with one integer field named `value`.
Use a private bearer token file (parent directory mode 0700, file 0600,
64 lowercase hexadecimal characters). Avoid storing the token in source or
passing it in a shell argument. Set the following operator environment
variables locally (substitute your emulator port and absolute token path):

```sh
export TERN_FIRESTORE_EMULATOR=1
export TERN_ALLOW_FIRESTORE_EMULATOR=demo-ternscript
export TERN_FIRESTORE_PORT=8080
export TERN_ALLOW_LISTEN=127.0.0.1:8135
export TERN_HTTP_BEARER_FILE=/absolute/private/token
./firestore-api
```

Send an authorized GET to `http://127.0.0.1:8135/scores/1` with your bearer
token, using a local HTTP client that can securely load the private token.
Never put this operator token in browser JS, Wasm, public frontend assets,
source control, or logs. This is not public multi-user authorization.
Firestore web UI gateway, writes, live Firebase IAM and other remote
database integrations into this backend remain future work.

Run the actual emulator/HTTP integration test:
`python3 tests/test_firestore_api.py` (uses the separately installed pinned
emulator and libcurl, as in `tests/test_firestore.py`).
