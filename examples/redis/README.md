# TernDB Redis (first key-value NoSQL driver)

Simple synchronous native Linux alpha.42 example:

```tern
use std.db

db.redis_open("cache")
db.redis_set_int("score", 42)
print(db.redis_get_int("score"))
print(db.redis_exists("score"))
```

Outputs 42 then 1 when run against the configured Redis server.
The logical namespace cache maps score to the Redis key cache:score.
All profile/key arguments are literal ASCII names, 1–64 bytes,
starting with a letter, then letters, digits, hyphen or underscore.
The application manifest declares `database_redis = "cache"`.

Operator setup: use an independently managed **local TLS-only Redis**
server, loopback binding, a valid localhost server certificate, verified
private CA and a restricted non-default ACL account. Restrict the
account to the intended namespace and exactly GET, SET, EXISTS; never
give an administrator/all-commands user to the app. Keep the password
and certificate as canonical absolute regular files owned by the running
user, 0600, under an owned private 0700 directory, no symlinks/hardlinks.
Password is 1–1024 printable ASCII non-space bytes with optional newline.
CA is PEM up to 64 KiB, maximum 8 certificates.

```bash
export TERN_ALLOW_REDIS=cache
export TERN_REDIS_PORT=6380
export TERN_REDIS_USER=tern_app
export TERN_REDIS_PASSWORD_FILE=/absolute/private/password
export TERN_REDIS_CA_FILE=/absolute/private/ca.pem
ternscript run examples/redis/main.tern
```

If your actual local server uses a different TLS port, use that port.
Avoid ambient REDIS* environment variables. Never commit secrets.
The driver does not accept a connection string or a raw command.
AUTH, GET, SET and EXISTS alone are implemented using length-framed RESP2.
set_int returns 1 on acknowledged success; get_int requires a canonical
signed 64-bit integer value and fails on a missing key; exists returns
0 or 1. The exists/get pair is not atomic. Errors are generic
TERN-R0303/exit72; do not automatically retry a SET after ambiguous I/O
failure since a write might have succeeded. There is no automatic
reconnection/pooling, expiration, arbitrary keys, concurrent operations,
Text/JSON/document values, remote host, HTTP callback, async, UI,
SQL mixture, or recovery from an operation error yet.

One independently selected runtime archive libtern_redis.a includes
Rustls/ring; SQLite-only and PostgreSQL-only apps do not link it.
The Redis server itself is not distributed or started automatically.

Tested with verified official Debian Redis 8.0.2 and liblzf packages
extracted rootlessly, TLS 1.2/1.3 verified localhost, restricted ACL, real
writes/reads and an isolated transport-stall probe. Re-run
`python3 tests/test_redis.py` with TERN_REDIS_SERVER set to a trusted
local Redis executable and TERN_REDIS_TEST_LIB for its optional test
library path. The test creates and destroys a synthetic server; it does
not touch the operator's real database.

References:
- [Redis TLS](https://redis.io/docs/latest/operate/oss_and_stack/management/security/encryption/)
- [Redis ACL](https://redis.io/docs/latest/operate/oss_and_stack/management/security/acl/)
- [Debian Redis server package](https://packages.debian.org/trixie/amd64/redis-server/download)
- [Debian Redis tools package](https://packages.debian.org/trixie/amd64/redis-tools/download)
- [Debian liblzf package](https://packages.debian.org/trixie/amd64/liblzf1/download)
