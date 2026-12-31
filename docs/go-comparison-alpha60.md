# Local Go comparison (alpha.60)
Go 1.27.5, official pinned checksum. TernScript native release profile.
Same Linux machine, server four pinned CPUs, load generator separate
CPU set, 16 clients, 128 requests per client, 64 warmups per run,
three alternating rounds, typed JSON GET response verified exactly.
Connection-close HTTP/1.1, no TLS or DB, no failures in all 6,144
measured requests per language.

Metric | TernScript | Go
---|---:|---:
Median successful requests/s | 1,033.35 | 1,241.10
Median of round p95 (ms) | 37.081 | 28.085
Median observed peak RSS (KiB) | 1,676 | 12,508
Median server CPU including warmup and startup/shutdown (s) | 0.9028 | 1.3099
HTTP executable (bytes) | 1,878,536 | 6,574,240
Hello executable (bytes) | 14,376 | 1,306,784
Errors | 0 | 0

Go leads throughput by 20.1%; TernScript used approximately 7.46x
less observed peak RSS in this narrow workload. Round-to-round
variation is material, particularly TernScript round 3 (628.82 req/s),
so cloud noise/preemption and transport behavior must be investigated.
Go standard net/http is statically linked CGO_DISABLED, TernScript links
system libc/libgcc dynamically. This is neither complete deployment-footprint
nor security-policy equivalence, TLS/DB/concurrency/production benchmark,
or universal language ranking. Raw results and reproducible benchmark
under benchmarks/go_compare. Go tools not included in distribution.
