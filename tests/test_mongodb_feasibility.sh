#!/bin/bash
set -euo pipefail
TEST_DIR="$(cd "$(dirname "$0")" && pwd)"
BASE="$(realpath "${TERN_MONGO_TEST_BASE:-$TEST_DIR/../../.tern-mongodb}")"
cd "$BASE"
D="$(mktemp -d -p "$BASE" fixture.XXXXXXXX)"
chmod 700 "$D"
pid=""
trap 'if [[ -n "$pid" ]]; then kill "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true; fi; rm -rf -- "$D"' EXIT
L="$BASE/root/usr/lib/x86_64-linux-gnu"
I="$BASE/root/usr/include"
gcc -Wall -Wextra -Werror -O2 -I"$I/libmongoc-1.0" -I"$I/libbson-1.0" "$TEST_DIR/mongodb_feasibility.c" -L"$L" -Wl,-rpath-link,"$L" -lmongoc-1.0 -lbson-1.0 -o "$D/smoke"
mkdir "$D/db"
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 1 -subj /CN=TernMongoLocalCA -addext basicConstraints=critical,CA:TRUE -keyout "$D/ca.key" -out "$D/ca.pem" >/dev/null 2>&1
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 1 -subj /CN=TernMongoWrongCA -addext basicConstraints=critical,CA:TRUE -keyout "$D/wrong.key" -out "$D/wrong.pem" >/dev/null 2>&1
openssl req -new -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -subj /CN=localhost -keyout "$D/key.pem" -out "$D/csr.pem" >/dev/null 2>&1
printf 'basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature\nextendedKeyUsage=serverAuth\nsubjectAltName=DNS:localhost,IP:127.0.0.1\n' > "$D/ext"
openssl x509 -req -in "$D/csr.pem" -CA "$D/ca.pem" -CAkey "$D/ca.key" -CAcreateserial -days 1 -extfile "$D/ext" -out "$D/cert.pem" >/dev/null 2>&1
cat "$D/cert.pem" "$D/key.pem" > "$D/server.pem"; chmod 600 "$D/server.pem"
port="$(python3 -c 'import socket;s=socket.socket();s.bind(("127.0.0.1",0));print(s.getsockname()[1]);s.close()')"
"$BASE/mongo7/root/usr/bin/mongod" --dbpath "$D/db" --bind_ip 127.0.0.1 --port "$port" --nounixsocket --wiredTigerCacheSizeGB 0.25 --auth --tlsMode requireTLS --tlsCertificateKeyFile "$D/server.pem" --tlsCAFile "$D/ca.pem" --tlsAllowConnectionsWithoutCertificates --logpath "$D/server.log" &
pid=$!
for _ in $(seq 1 100); do if ! kill -0 "$pid" 2>/dev/null; then cat "$D/server.log";exit 1;fi; if grep -q 'Waiting for connections' "$D/server.log" 2>/dev/null;then break;fi;sleep .1;done
grep -q 'Waiting for connections' "$D/server.log" || { tail -n 20 "$D/server.log"; exit 1; }
LD_LIBRARY_PATH="$L" "$D/smoke" "$port" "$D/ca.pem" "$D/wrong.pem"
