# Recursive numeric JSON contract
A real native TernScript HTTP backend and compiled TernScript Wasm frontend exchange a nested packet: Point records, a fixed array of points, Option<Point>, Result<Point,ErrorDetail>, and an empty Int array. The Node host is only the Wasm environment and HTTP client, not the application implementation.

From the extracted project root, in Linux/WSL, run the included native sample:
```sh
TERN_ALLOW_LISTEN=127.0.0.1:8095 ./dist/nested-contract-linux-x86_64
```
Then use another terminal:
```sh
node examples/nested_contract/ui/run.mjs
```
The included Wasm and exported contract snapshots match the native binary. Output shows two successful typed requests, optional and result cases, and empty array size. If editing either side, regenerate all contracts and binaries:
```sh
ternscript build examples/nested_contract/main.tern -o dist/nested-contract-linux-x86_64
ternscript contracts examples/nested_contract/main.tern > examples/nested_contract/ui/contracts.json
ternscript build examples/nested_contract/ui/main.tern --target wasm -o examples/nested_contract/ui/app.wasm
```
The project root README describes Rust/LLVM/Wasm linker setup. Server only binds loopback, no production/TLS/public deployment claim.
