# Native owned Text API
From project root:
```sh
ternscript build examples/text_contract/main.tern -o /tmp/tern-text-server
TERN_ALLOW_LISTEN=127.0.0.1:8096 /tmp/tern-text-server
# In another terminal:
curl -H 'Content-Type: application/json' -d '{"text":"hello"}' http://127.0.0.1:8096/text/1
```
Expected JSON string: `"halo 🌊"`. Local development only. No TLS or authentication. Contract exported by `ternscript contracts examples/text_contract/main.tern`.
