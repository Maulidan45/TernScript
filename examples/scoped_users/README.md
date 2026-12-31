# Scoped users with local TLS (Linux/WSL, development checkpoint)

`http.serve_routes_tls_users(port,max,"GET","/identity",identity,...)`
passes authenticated `user:Int` as the first parameter, then the ordinary
path `id:Int` and typed POST body if any. The principal is authenticated by
the native runtime, not a client-supplied header, URL, or JSON field.
The example stores notes using a composite (owner,id) key and counts only
the caller's rows. This is an illustration, not automatic tenant filtering
for every database query.

Scope strings are exact METHOD:/prefix, so changing route order does not
silently reassign permissions. Every principal has its own quota (default
20 requests/s, burst 20), and optional global admission remains. Health
requires valid authentication; a principal with scope "-" can only read health.
Invalid bearer gives 401; known forbidden method+prefix gives 403 before
body read; unknown routes, methods, malformed requests are handled normally.
Keys are long random 64 lowercase hex (32 bytes), unique; never publish
them or place them in TernScript, environment values, contracts, URL or
logs. No public listener, registration, revocation during process lifetime,
session/login/OAuth or production guarantee.

## Local demo

Run in a fresh temporary Linux directory with compiler already available:
```bash
umask 077
DEMO=$(mktemp -d)
mkdir -m 700 "$DEMO/private" "$DEMO/store"
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes \
  -days 1 -subj /CN=localhost -addext 'subjectAltName=DNS:localhost,IP:127.0.0.1' \
  -keyout "$DEMO/private/key.pem" -out "$DEMO/private/cert.pem"
python3 - "$DEMO/private/users" <<'PY'
import secrets,sys,pathlib
p=pathlib.Path(sys.argv[1])
p.write_text(f"1 {secrets.token_hex(32)} GET:/identity,POST:/write,GET:/count,GET:/profile,POST:/memo\n2 {secrets.token_hex(32)} GET:/identity,GET:/count,GET:/profile\n")
p.chmod(0o600)
PY
ternscript build examples/scoped_users/main.tern --profile size -o "$DEMO/server"
export TERN_ALLOW_LISTEN=127.0.0.1:8140 TERN_ALLOW_USERS=loopback
export TERN_HTTP_TLS_CERT_FILE="$DEMO/private/cert.pem" TERN_HTTP_TLS_KEY_FILE="$DEMO/private/key.pem"
export TERN_HTTP_USERS_FILE="$DEMO/private/users"
export TERN_ALLOW_DB_STORE=users TERN_DB_STORE_DIR="$DEMO/store"
"$DEMO/server"
```
In a separate terminal, set DEMO to the actual private path from above. Use
a local client that reads the credentials directly (not command line args).
See `client.py`. Example use: `python3 examples/scoped_users/client.py "$DEMO/private"`.
Require TLS verification; never use a proxy that strips authorization
or trusts a client-supplied user identity. Keep credential file permissions
0600 and parent 0700; restart deliberately after changing credentials.
The test fixture generates throwaway random keys and real local TLS.
