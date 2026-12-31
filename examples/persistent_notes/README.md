# Persist Unicode notes with TernScript
A local development example. All incoming text goes through typed JSON into a unique Text owner and is bound to a prepared SQLite statement. No interpolation or dynamic SQL. The matching GET server reads the same persisted database after restart. No production authentication or TLS.

Build both:
```sh
ternscript build examples/persistent_notes/main.tern -o /tmp/notes-write
ternscript build examples/persistent_notes/read.tern -o /tmp/notes-read
mkdir -m 700 /tmp/tern-notes-demo
export TERN_ALLOW_LISTEN=127.0.0.1:8097
export TERN_ALLOW_DB_STORE=notes
export TERN_DB_STORE_DIR=/tmp/tern-notes-demo
/tmp/notes-write
```
In another terminal:
```sh
curl -H 'Content-Type: application/json' -d '{"text":"Halo 🌊"}' http://127.0.0.1:8097/notes/42
```
The response is JSON string `"Halo 🌊"`. Stop the writer, run `/tmp/notes-read` with the same environment, and GET `http://127.0.0.1:8097/notes/42`. The string survives restart. The example returns an empty string for a missing note; this is an application choice, not the database query's default. Only one process may hold the private store lock at a time.

## Full-stack Wasm UI (alpha.15)
The `ui/` directory is a compiled TernScript frontend. Its manifest grants the exact POST write and GET read contracts. Generate both contract JSON files and combine endpoints in order (write first, read second):
```sh
ternscript contracts examples/persistent_notes/main.tern > /tmp/write.json
ternscript contracts examples/persistent_notes/read.tern > /tmp/read.json
python3 -c 'import json; a=json.load(open("/tmp/write.json"));a["endpoints"]+=json.load(open("/tmp/read.json"))["endpoints"];print(json.dumps(a))' > examples/persistent_notes/ui/contracts.json
ternscript build examples/persistent_notes/ui/main.tern --target wasm -o examples/persistent_notes/ui/app.wasm
node examples/persistent_notes/dev.mjs 8098 8097
```
Open http://127.0.0.1:8098 while the write server is running. Save a note; stop the write server and start the read server with the same store before clicking Load. One listener and one locked store per native process: the example switches server mode rather than serving both methods concurrently. The loopback proxy allows only fixed UI assets and exact /notes/{id} GET/POST routes with bounded data, no public access. Browser GUI not yet independently tested; actual compiled Wasm and real HTTP/store via simulated DOM are tested.

## Alpha.16: one native server for both methods
Instead of running separate write/read processes, build and start the new multi-route example:
```sh
ternscript build examples/persistent_notes/server.tern -o /tmp/notes-server
ternscript contracts examples/persistent_notes/server.tern > examples/persistent_notes/ui/contracts.json
ternscript build examples/persistent_notes/ui/main.tern --target wasm -o examples/persistent_notes/ui/app.wasm
export TERN_ALLOW_LISTEN=127.0.0.1:8097 TERN_ALLOW_DB_STORE=notes TERN_DB_STORE_DIR=/tmp/tern-notes-demo
/tmp/notes-server
```
Start the same loopback dev proxy 8098 and click Save and Load without changing server mode. The table also exports native numeric GET /version/{id}. The proxy grants only /notes/{id} GET/POST, not the version endpoint. Restart the native process (same store) to verify persistence. The separate legacy write/read files remain runnable.
