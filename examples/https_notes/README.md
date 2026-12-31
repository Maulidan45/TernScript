# Native HTTPS with operator bearer, local development
Native Rustls 0.23 TLS with ring crypto provider (classical, not post-quantum). No plaintext fallback, TLS1.2/1.3, HTTP/1.1 over exact loopback grant. The example requires both bearer and TLS permissions. Use an operator-owned cert/key in a private directory; the following generates an ephemeral **development-only** localhost certificate. Never publish the private key or bearer file.
```sh
ternscript build examples/https_notes/main.tern -o /tmp/tern-https-notes
mkdir -m 700 /tmp/tern-local-tls /tmp/tern-https-store
(umask 077; openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 1 -subj '/CN=localhost' -addext 'subjectAltName=DNS:localhost,IP:127.0.0.1' -keyout /tmp/tern-local-tls/key.pem -out /tmp/tern-local-tls/cert.pem)
python3 examples/authenticated_notes/create-secret.py /tmp/tern-local-tls/bearer
export TERN_HTTP_TLS_CERT_FILE=/tmp/tern-local-tls/cert.pem
export TERN_HTTP_TLS_KEY_FILE=/tmp/tern-local-tls/key.pem
export TERN_HTTP_BEARER_FILE=/tmp/tern-local-tls/bearer
export TERN_ALLOW_LISTEN=127.0.0.1:8101
export TERN_ALLOW_DB_STORE=notes
export TERN_DB_STORE_DIR=/tmp/tern-https-store
/tmp/tern-https-notes
```
In another terminal export TERN_HTTP_TLS_CERT_FILE and TERN_HTTP_BEARER_FILE pointing to the same files:
```sh
python3 examples/https_notes/request.py POST /notes/42 "Halo 🌊"
python3 examples/https_notes/request.py GET /notes/42
```
The CLI trusts the explicitly supplied local certificate and verifies the localhost hostname; no disabled validation. Server checks certificate/key compatibility on startup, not browser trust/validity semantics (client verifies). Both files must be private mode0600 in an owner0700 directory, no symlink/hardlink. Rotate by restarting. No public listener, HTTP2, ACME automation, multiuser flow or production audit.
