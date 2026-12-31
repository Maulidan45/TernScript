# Optional Unix HTTP readiness wake-up

Enable at runtime with `TERN_HTTP_WAKE_POLL=1` (and optionally
`TERN_HTTP_WORKERS=4`). Unset or any other value retains the previous
transport. No new network/permission effect is introduced. Not a Windows
networking port. The original thread still dispatches callbacks, and
bounded worker slots, request limits, deadlines and authentication remain.
A nonblocking Unix socket pair wakes the dispatcher after an event is
queued; notifications may coalesce, and a bounded 2ms fallback protects the
shutdown flag. Poll descriptor errors fall back to the former strategy.

## Results, 29 December 2026

- Staged local 3-round A/B: 36,864 measured requests, zero errors. Four
  workers median 768.20 to 1,201.35 requests/s; eight workers 1,282.19 to
  1,252.93. This stage did not include final polling error handling.
- Integrated A/B after error handling: 36,864 measured requests, zero
  errors; four workers median 568.67 to 780.30 (+37.2%), p95 79.037 to
  50.858ms; observed peak RSS medians 1608 to 1624 KiB. Median CPU seconds
  including warmup/start/shutdown 1.6101 to 2.0859. One worker 736.71 to
  810.02; eight workers 448.60 to 406.63, so keep opt-in and don't assume
  scaling. Host performance varied substantially between stage and integrated runs.
- Same-host matched Go comparison using opt-in and 4 CPU affinity: 12,288
  measured requests, zero errors. Tern 552.55 req/s, p95 69.563ms, median
  observed peak RSS 1,600 KiB; Go 687.35 req/s, p95 63.751ms, RSS 12,436 KiB.
  Go faster in this run; Tern about 7.77x lower observed RAM. HTTP program
  bytes Tern 1,882,632 dynamically linked, Go 6,574,240 stripped static.
  These are short local JSON GET workloads, not public serving, TLS or
  DB performance claims. Different policy/implementation and noisy host.
- Integrated release binaries and full runtime passed 28 unit and 981
  enumerated end-to-end assertions (plus HTTP checks). Initial test harness
  injected only the opt-in into child envs; follow-up tests explicitly
  preserve it across isolated harnesses, with normal-path controls.

Reproduce on a Linux development machine with built release workspace:

```sh
python3 benchmarks/http_wake_ab.py
TERN_COMPARE_WAKE=1 GO_BIN=/path/to/go python3 benchmarks/go_compare/benchmark.py
TERN_HTTP_WAKE_POLL=1 python3 tests/test_workers.py
TERN_HTTP_WAKE_POLL=1 python3 tests/test_shutdown.py
TERN_HTTP_WAKE_POLL=1 python3 tests/test_admission.py
```

Use an otherwise idle host; performance is workload-specific. Source
files `docs/http-wake-*-results.json` / `docs/http-wake-ab-alpha61-candidate.json`
and `docs/go-comparison-wake-alpha61-candidate.json` contain raw runs.

Follow-up control after enabling deterministic opt-in propagation in harnesses:
30 unit tests across the HTTP/full archives (including saturation), Clippy
for HTTP/full/Firestore-web, and 1,648 enumerated end-to-end assertions
(824 per configuration, existing path and opt-in): 289 workers, 251 shutdown,
111 admission, 74 real Firestore emulator API, 99 real Todo/API/Wasm/DB
checks per configuration. All passed. No claim of external production cloud,
independent review or public-deployment readiness.
