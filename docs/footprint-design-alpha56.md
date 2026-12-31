# Next release gate: measured footprint without sacrificing correctness

Dana specifically wants tiny developer, browser, server footprint even for
larger projects and high throughput; distinguish compressed package,
expanded prebuilt assets, OS toolchain prerequisites, executable, data size
and peak process memory. Current core ZIP 1.53MB excludes system libLLVM,
linker/C compiler; prior installed shared compiler+linker closure ~167MB.
Do not represent ZIP as total clean installation or infer million-client speed.

Implement concrete measured size/performance improvement: evaluate a pinned
Cargo small-runtime release profile (inherits release with opt-level="s"
or "z", LTO, strip; separate artifacts during A/B). Current native Tern
size builds use LLVM Os and section GC, but Rust static runtime archives
are built at release speed optimization. Compare the same compiler/source
and generated app profiles with alternative linked archives using existing
TERN_*_LIB explicit operator overrides. Prioritize libtern_full, task,
http, db, text, Firestore-web; if practical compare other runtime profiles.
Measure archive size, selective ZIP and expanded bytes, actual native
binaries for Hello/async/SQLite/HTTP, Todo/hybrid, scoped user TLS server,
representative 16-route and UI panel fixtures. Keep toolchain closure
separate; do not embed/download unnecessary Rust toolchain or databases.
Benchmark actual equivalent application workloads: repeat loopback HTTP
16/32 clients, honest p95/throughput + errors; representative TLS/DB
durability and RSS (fixed workload), compare size-optimized vs prior
release, not a single noisy sample. Source/dist actual regression and
isolated package verification required. Select smaller default only if
measured benefit and no meaningful regression (e.g. >5–10% throughput
loss across repeated tests), otherwise offer explicit small profile and
retain performance-oriented default, without duplicating archives in
minimal install. Explain tradeoff, exact bytes and limitations. No unsafe
flags disabling TLS checks, bounds, fuel, heap/drop, or authorization.
Avoid fake savings such as counting compressed bytes as installed size.

Potential additional coherent improvement: deterministic size-focused
bundle for existing demos (precompiled Wasm, host, contracts, minified
static asset where exact semantics independently tested), measured raw/gzip
and actual browser behavior. Do not duplicate dependencies per sample.
Keep the developer path concise, single build command. If a different
safe measured optimization works better, choose it based on results.
Then registry/signing and real cross-platform platform CI, larger release
gates including unchanged-candidate 72-hour soak and independent review.
