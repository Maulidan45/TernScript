# Alpha.33 vs alpha.34 dispatcher
Baseline compiler/runtime copied from alpha.33 verified dist. Candidate
from alpha.34 release workspace. Both compiled the identical benchmark
source per trial. Three consecutive baseline then three candidate trials,
followed by three alternating baseline/candidate pairs. No other test or
compile run in parallel. 32 Python clients x128 requests; each configuration
uses 1/4/8 transport workers, with 1 unchanged control. The benchmark checks
every JSON id/checksum and exact cap/zero exits. `summary.json` is computed
by `python3 benchmarks/dispatcher_report.py`.

This host varies materially; even the unchanged serial path changed.
Six-trial median throughput of 4 workers improved 1153.20 to 1658.26
requests/s; 8 workers declined 1990.47 to 1426.36; the serial reference
also declined 1832.03 to 1486.37. Therefore don't claim a universal speedup
or recommend 8 as automatically fastest.

A separate latency-oriented test is in ../dispatcher-light (one client,
128 sequential requests, three alternating pairs). There the unchanged
serial control was similar (438.53 -> 441.85 req/s). Four and eight workers
reduced median trial p95 from 5.198 to 2.834ms and 5.248 to 3.302ms.
These narrow local results do not measure production capacity, heavy
handlers, public networks, TLS, databases, or million-client concurrency.
