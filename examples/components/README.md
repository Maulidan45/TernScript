# TernUI reusable components (Alpha.52)

One component constructor `counter.mount` and one synchronous typed click
handler serve two independently stored counters. The instance ID is passed
as an exact signed 64-bit Int, captured when binding the listener (never
read from an event or DOM data attribute).

```tern
fn advance(index:Int) {
    let keys=["left_count","right_count"]
    let key=keys[index]
    ui.set_state(key,ui.read_state(key)+1)
}
ui.on_click_int("left_add",0,advance)
ui.on_click_int("right_add",1,advance)
```

`ui.remove(id)` removes only an entirely instance-generated DOM subtree
inside the authorized UI root. It removes associated listeners and reactive
bindings; app-owned signal keys persist until instance disposal, so
remounting can reuse state. Caller-owned nodes or generated containers
holding foreign child elements are refused before mutation. Detached or
relocated-outside-root old listeners cannot execute. Disposing the app
removes remaining generated nodes/listeners and clears signal state.

## Try this already-built demo locally

1. Extract the ZIP into a new folder.
2. Open Windows PowerShell inside that folder (it must contain index.html).
3. Run `py -m http.server 8090 --bind 127.0.0.1`.
4. Open `http://127.0.0.1:8090` in your browser. No VPS, Node, npm or
   compiler is required to try the compiled demo. Stop with Ctrl+C.

## Build from source (Linux x86-64/WSL)

```bash
ternscript build main.tern --target wasm --profile size -o app.wasm
```

The local `counter.tern` module and explicit `ui_dom=true` manifest are
required. The Wasm module and minimal JS host use no framework dependency.
This is a bounded, reusable component function capability, not a full
declarative component framework or production certification.
