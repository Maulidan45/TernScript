# TernScript hybrid notes: Wasm + native HTML
One local dev server, same native TernDB store:
- / interactive compiled TernUI/WebAssembly notes UI.
- /notes/42 typed JSON Text GET/POST, called by Wasm.
- /page/42 a genuinely native server-rendered HTML page displaying
  the same saved note as escaped text. Up to 1024 Unicode scalars of
  longer-than-4096-byte notes are shown, with a truncation notice.
- /version/0 typed numeric JSON API.

From inside this example directory, with TernScript on PATH:

```sh
mkdir -m 700 store # first run only
TERN_ALLOW_LISTEN=127.0.0.1:8115 TERN_ALLOW_DB_STORE=notes TERN_DB_STORE_DIR="$(realpath store)" ternscript dev . --port 8116
```

Open http://127.0.0.1:8116/ in a local browser. Save a note, click
**Open the server-rendered note**, then return with browser Back.
The SSR page does not execute JS or Wasm; it is ordinary HTML navigation.
Restart the dev supervisor and Load the note again to confirm persistence.
The typed JSON and HTML route media are distinct and checked.
The dev proxy never exposes source or store files. For contracts after editing:

```sh
ternscript contracts server.tern > ui/contracts.json
```

This is local development only, not client hydration, public hosting,
or production certification. Keep the store private and do not commit it.
