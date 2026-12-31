# Local comparison with Go
Pinned official Go1.27.5 x86-64 Linux binary archive and SHA256:
https://go.dev/dl/go1.27.5.linux-amd64.tar.gz
174b28eaedab04ef98bf14ee72d24122d14f66fcde618c76028b61d9f88fff91

Run after building TernScript in release mode, on an otherwise idle Linux
machine. GO_BIN points at the verified Go compiler; no Go modules are
fetched (standard library only). The harness pins the same server CPU
set for both languages and uses disjoint client CPUs when possible,
three alternating rounds, same HTTP/1.1 JSON route, connection-close,
warmups and exact body validation, records latency/RPS/peak observed RSS
and CPU including startup/warmup/shutdown. Typed Tern runtime has its own
permission and bounded worker model; Go implementation uses net/http.
Go is statically linked with CGO disabled, Tern dynamically links system
libc/libgcc. This is comparative evidence for one bounded local workload,
not general language superiority, security parity or production load.
Use TERN_GO_REPORT to choose a new report path (defaults to docs).
