# Progress log — 0.1.0-alpha.7
Date: 2026-12-29 WIB. Alpha.1–6 remain separate verified checkpoints.

## Implemented and verified in alpha.7
- Real native typed GET and POST routes. Compiler verifies local synchronous handler, literal canonical prefix, path Int, POST exact scalar record (Int/Float/Bool) and return scalar/record/array/Option/Result. Transitive nested listeners rejected. Generated LLVM adapter copies validated scalar values into record and emits bounded JSON via typed operations. Valid user data cannot alter JSON structure through escaping; nonfinite/oversized output returns 500. No raw request storage or dynamic pointer exposed in language. Success fixed 200; prior Response API retained for custom statuses.
- JSON Schema 2020-12 export from checked contracts via contracts CLI/context, with endpoint metadata. JS browser/Node host helper validates exact request/response shape, safe integer precision, bounded streamed response and timeout; supports BigInt/string path ID. Actual Node fetch accepted two real native POSTs; client rejects malformed request/response and oversized responses. Real browser GUI not verified; no native Wasm fetch integration or same-origin static router yet.
- All HTTP routes migrated from prior third-party HTTP parser to a strict bounded local HTTP/1.1 single-request TCP transport. 8192-byte header, 16384-byte body, 65536-byte response limits; duplicate/ambiguous framing, chunked/expect/upgrade rejected; no oversized body drain; 3s total read/write deadlines individually, 30s idle accept, 1..10000 connection cap. Explicit compiled port allowlist and operator loopback grant maintained. Serial development server, handler CPU not preempted, no TLS/auth/public traffic/HTTP2/keepalive.
- 143 Rust tests passed (including 4 new request/schema/JSON writer runtime tests across standalone and combined units). 95 actual contract/HTTP checks, real Node client integration, 47 Text, 36 native/Wasm, 24 async task runtime, 4 TernScript language tests; package/lock/archives reproducible build, LSP, existing HTTP/DB, Wasm simulated UI regressions passed. Rustfmt/Clippy warnings denied and offline release build passed.
- Short local legacy typed API smoke benchmark: 800/800 correct, 8 local clients, 2557.92 req/s, p95 4.539ms, binary 424,344 bytes (prior 649,720 bytes). Serial safer bounded transport trades throughput for constraints; no TLS/DB, not production load. Hello native 14,376 bytes p95 1.095ms vs C same size 1.098ms; Wasm 163 bytes excluding bridge. No broad comparative claim.

## Prior capabilities
See docs/PROGRESS-alpha6.md: statically typed LLVM native and Wasm, fixed scalar aggregates, tagged sums, affine Owned and bounded UTF8 Text, resource IR/effects, lexical loans and cross-function Text transfers, optional SQLite in-memory, bounded tasks/channels, reactive Wasm host, local package manager, fmt/lint/LSP/VSIX, tests and SBOM.

## Still incomplete toward 1.0
- Generic/nested aggregates, general lifetime inference, standalone whole-program MIR, parser recovery, compiler optimization and native Windows/macOS/ARM.
- Persistent DB and schema migration, generalized route groups, request strings/owned JSON values, asynchronous networking/TLS/HTTP2/WS, authentication/authorization and observability.
- Rich TernUI components, integrated Wasm fetch, actual full-stack browser verification, router/forms/SSR/hydration.
- Remote registry/transitive version solver, full IDE, signed artifacts, external independent security review and complete conformance/72-hour representative soak. Never call this production-ready.

Next: bounded persistent SQLite with explicit least-privilege file capability and reproducible migrations; then reference full-stack application. Maintain strict release gates.

Packaged dist checksums verified; unsigned Cargo SBOM 66 components (former HTTP dependency removed from lock). Local VSIX 0.1.7 ZIP/XML/JS syntax verified. See docs/verification-summary.txt and separate raw test logs.
