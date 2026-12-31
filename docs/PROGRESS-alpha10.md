# Progress log — 0.1.0-alpha.10
Date: 2026-12-29 WIB. Alpha.1–9 remain separate verified checkpoints.

## Implemented in alpha.10
- Real nested copyable nominal data: RecordDef fields accept full safe Ty; Array/Option/Result carry scalar or nominal record items. Record fields may be records, fixed arrays and tagged variants. Explicit records can wrap more complex nested containers. No unrestricted recursive generics or dynamic heap aggregates, no affine/loan/Response/Unit record payloads.
- Exact semantic unification and annotations for field/constructor/replacement, RECORD category distinct from AGG so recursive unification is prevented. Layout DAG verification rejects recursive values even zero-length cycles, checks conservative 64KiB/value, 12 aggregate levels, 8192 expanded nodes incl zero-length items, max1024 records/array elements and 128 fields. LLVM record declarations topologically ordered. Explicit generated slots up to conservative 256KiB per function, Wasm stack reserve 1MiB (not proof against recursion/spills).
- Chained mutable places through checked fields/indices, indices evaluated once left-to-right and bounds before RHS. Value-copy snapshots unaffected by writes. Array<Record> iteration/indexing, record Option/Result match and transfer by value across functions.
- Public modules with explicit nominal record-containing signatures supported via inference. Module loader remaps composite record IDs and fields; structurally identical record types across modules remain distinct.
- Native JSON typed response serializer and exported schema recursively include nested record/array/variant values; contract sites and expansion bounded. Nested POST input/Wasm API response/request remain flat typed subset; unsupported shapes rejected before codegen. 
- New actual native/Wasm tests across debug/release/size: nested value copy, checked chained mutation, record arrays/sums, forward definitions, bounds evaluation order, empty array, module remapping and nominal mismatches, layout caps/cycles, heap/loan escapes, recursive constraints, real nested JSON responses and schema.

## Prior capabilities
See docs/PROGRESS-alpha9.md and earlier snapshots: compiled TernUI real Wasm + simulated DOM with typed API client grants, same-origin local proxy/native backend/persistent TernDB, typed HTTP, checked Text ownership/resource IR, native async bounded tasks, fmt/lint/LSP, local package manager/archives/SBOM.

## Still incomplete toward 1.0
- Direct arbitrary generic nesting, dynamic heap collections, general lifetimes, full independent typed MIR/optimization, native Windows/macOS/ARM.
- Recursive POST request/Wasm API contracts and owned strings across network, generalized transactions/remote DB, public TLS/HTTP2/WS and authentication, observability.
- Rich declarative UI/forms/router, SSR/hydration, actual browser certification, full-stack production deployment.
- Remote registry/transitive solver, comprehensive IDE/compiler conformance, signed cross-platform artifacts, independent security review and 72-hour representative soak. Production 1.0 gate not met.

Next: extend checked recursive JSON request and Wasm ABI to copyable nested values without introducing unsafe lifetimes; then broader developer workflow and hardening.

## Verified alpha.10
149 Rust tests, 56 nested native/Wasm/layout/module/JSON checks, 15 frontend ABI negatives and real full-stack Wasm+simulated DOM/actual backend regression, 101 store, 95 HTTP, 47 Text, 36 existing native/Wasm differential, 24 native async, 5 language files passed. Offline build, rustfmt/Clippy, LSP and package regression, local VSIX and dist checksums PASS. 66 component unsigned Cargo SBOM. Short HTTP 800/800 / 2717.72 req/s / p95 4.781ms (no TLS/DB). Hello native 14,376 bytes p95 1.104ms, C same size p95 1.085ms; Wasm 164 bytes with 1MiB reserved linear-memory stack, host excluded. No production-ready claim.
