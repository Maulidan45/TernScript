# Requested reference applications (alpha.32)

These are actual runnable TernScript examples, not source renamed from another
language. They demonstrate the supported subset, not the full master spec
or a production deployment.

| Requested example | Source / evidence |
|---|---|
| Hello World | `examples/hello.tern`, native and Wasm builds, `benchmarks/hello.py` |
| Calculator | `examples/calculator.tern`, compiler and language regression |
| CLI application | `examples/cli/main.tern` and `examples/cli/stdin/main.tern`, actual native argument/input checks |
| JSON parser | `examples/json_parser/main.tern`, native strict JSON; `examples/json_ui` actual Wasm/browser viewer |
| File processing | `examples/file_processing/main.tern`, private UTF-8 input and transformation |
| Concurrent task | `examples/async` and `examples/channels`, cooperative scheduling/channel tests |
| HTTP server | `examples/ternweb/main.tern`, actual bounded loopback transport |
| REST API | `examples/typed_api`, `examples/typed_contract`, `examples/todo/server.tern`, real typed GET/POST |
| Database CRUD | `examples/todo/server.tern`, real prepared parameters and persistent create/read/update/delete |
| Interactive counter | `examples/ternui/counter.tern`, actual Wasm and simulated-DOM events; `examples/persistent_counter` full-stack |
| Full-stack Todo | `examples/todo`, native API/SQLite/Wasm and actual Chrome create/update/complete/reopen/delete/restart |
| Full-stack dashboard | `examples/todo/ui/main.tern`, typed dashboard total/pending/completed/eight slot states; actual Chrome renderer |
| Authentication integration | `examples/authenticated_notes` and `examples/https_notes`, actual bearer, private key, TLS/auth regressions |
| High-concurrency benchmark server | `examples/benchmark_server/main.tern` and `benchmarks/http_parallel.py`, actual bounded compiled server with 32 local clients, 4096 exact responses per transport-worker configuration; development benchmark, production load/soak pending |

See each example README and `docs/verification-summary.txt` for its verified
scope, grants and limitations. No public route, GUI coverage across all
platforms or 1.0 production certification is inferred.
