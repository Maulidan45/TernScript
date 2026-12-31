# Native server-rendered pages (alpha.38)

```sh
ternscript build examples/server_rendered/main.tern -o ssr-demo
TERN_ALLOW_LISTEN=127.0.0.1:8113 ./ssr-demo
```

Open http://127.0.0.1:8113/page/1 and /page/2 in a browser. A native
TernScript synchronous handler receives the checked numeric path id and
returns owned Text with one strict page-data JSON document. The server
renders HTML from that data, not raw author markup. The same server also
returns typed JSON from /metric/42. No Node, JavaScript or Wasm is needed
to view these server-rendered pages.

The example is loopback-only, bounded to 100 accepted connections per
run. For private operator HTTPS/bearer follow the documented routes TLS
configuration. HTML endpoints are explicitly marked contentType:text/html
in the exported contract, and cannot be bound to JSON-only Wasm clients
; alpha.40 dev can expose mixed HTML/JSON as separate browser-navigation routes (see hybrid_fullstack). No public deploy, client
hydration or arbitrary HTML output is implemented.
