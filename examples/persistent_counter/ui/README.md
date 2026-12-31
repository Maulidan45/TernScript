# TernUI persistent counter
The UI logic is TernScript compiled to real WebAssembly. The backend is native TernScript; values persist in TernDB. Node is only the local development static/proxy host, not an interpreter or implementation of either application's business logic.

From the TernScript project root after installing LLVM 19 (Linux/WSL):
```sh
mkdir -m 700 db-data
dist/ternscript-linux-x86_64 build examples/persistent_counter/main.tern -o counter
dist/ternscript-linux-x86_64 contracts examples/persistent_counter/main.tern > examples/persistent_counter/ui/contracts.json
dist/ternscript-linux-x86_64 build examples/persistent_counter/ui/main.tern --target wasm -o examples/persistent_counter/ui/app.wasm
TERN_ALLOW_DB_STORE=counter TERN_DB_STORE_DIR="$(realpath db-data)" TERN_ALLOW_LISTEN=127.0.0.1:8093 ./counter
```
Wasm builds additionally require the pinned linker (see root README). The release already includes the compiled native and Wasm samples; alternatively use dist/persistent-counter-linux-x86_64 and skip the build commands.

In another terminal:
```sh
node examples/persistent_counter/dev.mjs 8094 8093
```
Open http://127.0.0.1:8094/ in your own browser. Enter an integer change and click Save; enter 0 to load the saved value. Cancel stops local waiting, not a network transaction already committed at the server. Reload/sync the counter before retrying after cancellations/timeouts. The native example exits after 10 connections, restart it with the same private directory to retain values.
The explicit same-origin development proxy serves fixed assets and sends only the checked counter route to the local native backend. This is **not a public deployment server**.

Verified in Node using actual Wasm binaries, simulated DOM events and live local proxy/backend/database: two writes, restart/load, input validation, cancellation, stale callback suppression, error and deadline. Actual desktop browser rendering remains unverified in the isolated development environment.
