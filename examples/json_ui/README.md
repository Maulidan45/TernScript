# JSON viewer in TernScript WebAssembly
Run from the release root:
```sh
./dist/ternscript-linux-x86_64 build examples/json_ui/main.tern --target wasm --profile size -o examples/json_ui/app.wasm
python3 -m http.server 8000 --bind 127.0.0.1 --directory examples/json_ui
```
Open http://127.0.0.1:8000/ on the same computer, or open the self-contained
standalone.html with a supported local browser. The actual validated JSON
query and quote are called by compiled TernScript Wasm event handlers;
textContent displays literal strings, never HTML injection. Missing/null
names and malformed/duplicate JSON are handled; a non-string present name
is a type fault, closing the instance. Node/simulated DOM and actual sandbox-enabled headless Chrome verified; standalone HTML also opened directly from disk and its input/click worked. Other browsers and interactive desktop/mobile certification remain open. No network/API permission is needed for
JSON operations; UI has an explicit root grant.
