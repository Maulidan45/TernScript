# Atomic ledger example (local development only)
Demonstrates a bounded static transaction callback with two Int arguments, two account updates and an owned Unicode audit label. All three writes are persisted together, status 0; nonzero status rolls back. The loopback HTTP example is not an actual financial application, has no authentication and must not be exposed.
```sh
ternscript build examples/ledger_transaction/main.tern -o /tmp/tern-ledger
mkdir -m 700 /tmp/tern-ledger-demo
TERN_ALLOW_DB_STORE=ledger TERN_DB_STORE_DIR=/tmp/tern-ledger-demo TERN_ALLOW_LISTEN=127.0.0.1:8099 /tmp/tern-ledger
```
Another terminal:
```sh
curl -H 'Content-Type: application/json' -d '{"amount":25,"destination":2}' http://127.0.0.1:8099/transfer/1
curl http://127.0.0.1:8099/balance/1
```
The total remains 100 and source becomes 75; an insufficient-balance transfer returns status 3 without any durable write. Reopen the same store to verify persistence. There is no public TLS/auth, arbitrary transaction SQL, concurrent writer, or request-isolation guarantee.
