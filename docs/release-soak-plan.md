# Release gate: soak testing started early, not waived

Dana requested the fastest possible stable 1.0. Preparing the harness
while other features are implemented avoids starting all test engineering
after the candidate is ready. A rehearsal is not a stable release test.

`benchmarks/soak_todo.py` uses a fixed hash-identified candidate compiler,
a compiled native Todo server (separate hash), private disposable SQLite
store and loopback HTTP. It performs actual mixed insert/update/read/
complete/reopen/delete, Unicode/literal text, four parallel read clients,
exact summary/state and readback, periodic graceful restart and full
durability check. Every successful request is counted. Failures abort,
record elapsed/error, never silently retry. Samples include p50/p95/p99,
server RSS and peak store bytes, UTC start/finish, restart count and
candidate/executable/source SHA256. Restart before bounded listener cap.
No real user data, Akalira VPS or live external service.

A short Alpha.52 rehearsal is included. The real 72-hour run must use the
earliest eligible **unchanged, verified** candidate; an implementation
or security fix invalidates the affected candidate's soak. Use an isolated
persistent authorized host capable of continuous 72h execution, not
short-lived CI jobs, not a production Akalira server. Do not claim 72h
if the host suspends or process aborts. Archive logs and independently
verify actual elapsed/requests/errors/state and artifact hashes.

Example only, not executed in Alpha.52:
```bash
python3 benchmarks/soak_todo.py --seconds 259200 --restart-every 600 \
  --cycle-interval 1 --candidate <verified-release-hash> \
  --cli ./dist/ternscript-linux-x86_64 --report ./soak-rc1.json
```
Representative production gate still needs an expanded application
workload, real cross-platform CI, component/browser lifecycle, authenticated
API, concurrency/quotas, remote data driver checks within authorized scope,
memory and disk growth analysis, adversarial boundary tests, independent
security review. The 8-slot local fixture uses serial callbacks and
bounded restarts; it cannot establish million-user throughput or general
production capability. Ordinary target CI and documentation can progress
while a valid fixed-candidate soak runs. Stable labels must follow evidence
rather than an arbitrary alpha number.
