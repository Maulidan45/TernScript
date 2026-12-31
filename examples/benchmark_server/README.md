# Bounded concurrent benchmark server
Actual native TernScript typed HTTP server, one checked numeric route. Body
contains the requested Int and a deterministic modulo-97 checksum; no DB,
TLS, file access, or application side effects.

Build from project root and run locally:
```sh
./dist/ternscript-linux-x86_64 build examples/benchmark_server/main.tern -o ./benchmark-server
TERN_ALLOW_LISTEN=127.0.0.1:8112 TERN_HTTP_WORKERS=8 ./benchmark-server
```

The sample accepts at most 4096 connections and then drains/exits. It is
loopback-only, not a production service. Bounded connection workers allow
network phase concurrency; checked application callbacks are still serial
on the original thread. Compare measurements with the actual checked-response
runner (it builds a temporary copy with a fresh port and exact request cap):

```sh
python3 benchmarks/http_parallel.py
python3 benchmarks/http_parallel.py --clients 16 --per-client 16 --workers 4
```

Default 32 concurrent clients, 128 requests each, worker settings 1,4,8
sequentially. Per request verifies status, entire JSON body, exact id and
checksum. Reports measured wall time, successful throughput, latency
percentiles and errors; rejects unsuccessful or incorrect runs. This is a
local benchmark on the current machine, not evidence of millions of
concurrent requests, public deployment capacity, or a 72-hour soak test.
