# TernScript routed SSR + Wasm enhancement (alpha.53)

The server renders a real HTML page from strict JSON fields:
`title`, `heading`, `paragraphs`, and an exact signed64 integer
`counter`. `GET_HYDRATE` is explicit, limited to plaintext loopback
`http.serve_routes` with a static port, and needs
`permissions.network_hydrate=true`. The operator must also set
`TERN_ALLOW_HYDRATE=loopback`. Ordinary `GET_PAGE` remains completely
script-free with its existing fixed CSP.

The native renderer produces a fixed `tern-root` and counter output,
a disabled button, and one same-origin `/app.mjs` module tag.
Compiled Wasm reads the existing exact Int, attaches an event handler,
binds reactive state and enables the button. It does not re-create
the HTML or treat DOM state as backend authorization. The page is
readable if JavaScript is disabled. The local frontend handles
pagehide/pageshow disposal and BFCache restoration.

## Run locally on Linux/WSL
Prebuilt TernScript compiler, native full runtime archive, LLVM 19, C linker,
wasm-ld and Node are required. No npm framework dependency or external
service, and no user data. From the TernScript package root:

```bash
export TERN_ALLOW_LISTEN=127.0.0.1:8136
export TERN_ALLOW_HYDRATE=loopback
./ternscript dev examples/hydrated --port 8098
```

Open http://127.0.0.1:8098, choose one of the counter pages. The dev
server supplies the exact same-origin static Wasm/JS assets and special
validated hydration CSP, distinct from ordinary SSR. No bearer/TLS
operator routes are proxied by dev. The direct native listener emits
HTML but does not serve frontend assets by itself. To change route
contracts, regenerate `ui/contracts.json` using `ternscript contracts`.

Stop with Ctrl+C. Do not expose this local dev server to the internet.
This is scoped SSR enhancement, not general-purpose arbitrary HTML
hydration, client-side routing or production authentication.
