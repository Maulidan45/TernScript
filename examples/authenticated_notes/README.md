# Authenticated TernWeb local API
This is the explicit bearer-protected loopback listener; unauthenticated native examples have not changed. Do not expose this plaintext listener to the internet. It is not an authenticated browser application; an authorized server-side gateway with TLS/session handling is still required.
```sh
ternscript build examples/authenticated_notes/main.tern -o /tmp/tern-auth-notes
python3 examples/authenticated_notes/create-secret.py /tmp/tern-auth-secret/key
mkdir -m 700 /tmp/tern-auth-store
export TERN_HTTP_BEARER_FILE=/tmp/tern-auth-secret/key
export TERN_ALLOW_LISTEN=127.0.0.1:8100
export TERN_ALLOW_DB_STORE=notes
export TERN_DB_STORE_DIR=/tmp/tern-auth-store
export TERN_HTTP_ACCESS_LOG=1  # optional safe metadata only
/tmp/tern-auth-notes
```
In another terminal set the same TERN_HTTP_BEARER_FILE and run:
```sh
python3 examples/authenticated_notes/request.py POST /notes/42 "Halo 🌊"
python3 examples/authenticated_notes/request.py GET /notes/42
```
A request without the bearer (including GET /health) returns 401. Header secrets are never part of the source, exported contract, compiled Wasm or app config. The server loads the private file at startup; restart for rotation. The generation script refuses an existing file. Never publish that file or send the token in chat. Metadata logging is opt-in, contains sequence/status/response bytes/duration/protected flag/write outcome only, not path/body/Authorization.
