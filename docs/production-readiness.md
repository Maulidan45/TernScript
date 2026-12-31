# Production readiness: evidence, not alpha numbers

> Historical planning document. The current grouped RC.1 acceptance and beta.5 evidence are in [rc1-release.md](rc1-release.md). Dana deferred the 72-hour official soak; the completed beta.5 one-hour gate is not equivalent. Open scope and independent-review requirements remain explicit.

## One alpha per readiness gate (Dana, 30 December 2026)

- Alpha.74: async, concurrency, memory safety.
- Alpha.75: frontend, backend, database, standard library.
- Alpha.76: native compiler and installer across target platforms.
- Alpha.77: load, stability and resource efficiency (and next private main backup).
- Alpha.78: security audit and real application verification.
- Alpha.79: frozen release candidate and continuous 72-hour representative soak.

Each alpha can have multiple internal implementation/test checkpoints. The gate is not passed just because an individual feature or checkpoint succeeds. Keep the same alpha number until that gate's supported scope and acceptance tests are verified. Continue the broader platform project; do not claim full production support without actual evidence.

## Target and scope
First release target: a pinned Linux x86_64 native backend with TernScript-generated WebAssembly frontend and local TernDB SQLite, one real reference application (Todo). This is a narrower initial deployment target, not a waiver of native Windows, macOS, ARM, iOS and other platform goals. Cross-linked Windows PE and QEMU ARM ELF are preview evidence, not physical platform certification. No stable 1.0 claim until applicable gates pass.

| Gate | Current state during alpha.79 candidate verification | Evidence required next |
|---|---|---|
| 1. Compiler/runtime/async/memory | Verified supported native foundation: timed receivers/senders, copyable task frames, direct affine Text/List cancellation cleanup and bounded async granted file integer I/O. 95 source checks and exact distribution verified; unsupported nested owner suspension/loans and blocking capabilities still fail closed. | Broader native async network/database integration and library functionality belong to gate 2; independent security audit in gate 5. |
| 2. Reference app/full stack | Verified supported single-operator Linux reference: native embedded Todo, real Chrome, exact acknowledged state through restart/backup/restore/rollback, scoped prepared PostgreSQL Text and native/Wasm finite Float parsing. Full source and distribution regression passed. | Broader remote/network async, connector interoperability and public authenticated embedded UI remain unsupported. Independent real app review, production-shaped workloads and freeze remain subsequent gates. |
| 3. Installation/platform | Verified initial Linux x86-64 developer install, upgrade, doctor, native Hello and actual installed fullstack browser. Exact Windows portable package/PE cross-build and ARM64 package/QEMU completed as previews. | Actual Windows x64 package installation/compile/run and native web port, physical ARM, macOS/iOS/mobile validation remain open; do not claim universal support. |
| 4. Workload/footprint/availability | Verified supported local reference matrix: 49,152 exact read/static responses up to 64 clients, sustained 59,675 mixed responses, CPU/RSS/disk, latency, exact state and recovery; compact app 34.78% smaller. | Public-production and many-tenant workload, independent security review and official frozen 72h soak remain. No million-concurrent claim. |
| 5. Security/operational review | Verified scoped internal review and real local application tests: embedded adversarial boundary, separate authenticated TLS tenant workspace, hardened snapshot envelope, current pinned advisory scan and exact regression. | Independent external review, physical platforms and public embedded/real internet deployment remain outside initial scope. Official frozen candidate 72h required. |
| 6. Frozen release candidate soak | Exact alpha.79 candidate verification complete. Official 72h has not started at archive generation. | Live frozen artifact/config digest, continuous host/measurement heartbeat and 259200 seconds, zero errors, exact state and resource bounds. Interruption or candidate change requires restart. |

## Rehearsal design before freezing
Use one isolated non-customer Linux environment (no model-serving VPS or paid compute). Existing Todo test routes/forms provide a known-good baseline. Record build SHA256, runtime and database versions, fixture/manifest, config, workload seed, exact expected records, and start/end UTC. Measure expected response correctness (not just HTTP 200), unexpected errors, p50/p95/p99 latency, request/admitted concurrency, CPU, RSS, disk growth, acknowledged write persistence and SQLite integrity. Test:
1. Browser authentic CRUD and persisted list; record exact acknowledged write IDs/expected values.
2. Controlled concurrent API/worker writes/readbacks with bounded admission and deterministic fixture.
3. Graceful restart and re-open; all acknowledged rows match.
4. Backup using a transactionally consistent SQLite method, restore to separate isolated copy, check `PRAGMA integrity_check` and exact rows; never overwrite primary live data for a test.
5. Roll back app binary/config to previous compatible artifact without rolling back acknowledged data; verify current schema compatibility and data. If incompatible, fail release gate and document migration plan instead of blindly reverting files.
6. Repeat short soak and capture metrics to durable backup before committing official threshold and 72-hour run. Host reset must not silently be counted as successful continuous soak.

A release note should state each gate accurately as verified/in progress/pending and next evidence, rather than treating the alpha number as a percentage or giving a speculative ETA.

### Alpha.74 internal checkpoint 2 (historical development)
The isolated stage verified `send_for(channel,value,timeout_ms)` typed Bool and direct Text/List frame cleanup on normal completion, cancellation, invalid status, deadlock, and repeated groups. The integrated gate 1 verification is now recorded separately. General async socket/file/DB I/O is not implemented; blocking capabilities remain denied transitively inside cooperative task groups. Nested owning records/variants and lexical loans across suspension remain explicitly denied. Do not equate this substep with gate 1 completion.

### Alpha.75 supported candidate matrix (verified scope)
- **Frontend:** generated Wasm with existing UI components, SSR/SSG/hydration as separately tested; standalone native `build-app` embeds a fixed local static asset allowlist and same-origin typed JSON frontend. No arbitrary asset routing, public security or authenticated embedded UI promised.
- **Backend:** native Linux x86-64 typed TernWeb with bounded worker/admission, separate existing TLS/auth profiles. Embedded UI is loopback-only single operator; do not expose it to untrusted browsers or an internet-facing reverse proxy.
- **Database:** local persistent SQLite with manifest/operator grants, safe parameters, offline lock-protected backup/restore (new target snapshot only). PostgreSQL TLS standalone typed Int/Text read/write; existing MariaDB, Redis, MongoDB and Firestore operations remain capability-specific and separately tested. No arbitrary driver mixing, general async network/DB I/O or universal remote production support.
- **Standard library:** current scoped Text/collections/JSON/IO/math functions; newly supported strict finite Float parsing (borrowed Text, Option<Float>, native and Wasm), no new dependencies.
- Candidate reference app: bounded single-operator Todo app, exact acknowledged rows, real browser, controlled restart, separate restore and rollback. Broader workloads, platform installations, independent security review and frozen 72h soak remain gates 3-6. No stable production certification.

### Alpha.76 platform scope (verified initial Linux and previews)
The supported Linux x86-64 developer profile installs from a local verified ZIP into a separate version directory in an existing owner-only (0700) root. Installer uses Python 3 for setup only; normal native applications need no Python, Rust or Node runtime. The compiler still needs a trusted compatible system LLVM19 and C linker (wasm-ld for Wasm). No automatic network download, system PATH change, admin/sudo, overwriting, or mutation of an existing application project. Explicit upgrade means independently installing the new version and choosing its compiler path, preserving the prior version. Verify the complete archive SHA256 against a trusted release source.

Windows x64 portable native CLI and PowerShell installation/smoke are preview until tested on the exact package on physical Windows (no WSL). Required Windows LLVM-mingw and optional Wasm toolchain are separate; no full native Windows web/DB support claim. Linux ARM64 portable compiler/runtime and QEMU are preview evidence, not physical ARM installation. macOS, iOS and other mobile native toolchains remain unverified; desktop WebKit is not actual iOS Safari.

### Alpha.77 workload design
Use the same Linux single-operator native embedded Todo application, TernDB and generated Wasm front end, local synthetic data only. Pin candidate/compiler/archive digests, loopback scope, workload cap, admitted client/worker counts, and CPU affinity for comparisons. Report rate, p50/p95/p99, CPU seconds, peak observed RSS, store and executable bytes, exact expected state and recovery. The representative app accepts eight independent task slots; this is not a many-tenant public production service. High-load matrix may use explicit fixture connection cap 10,000 with controlled restarts; this is not a relaxed cap for actual production. Compare normal and compact runtime with the same workload; keep existing worker defaults unless supported evidence justifies a behavioral change. Preserve exact security and error response semantics. Official frozen continuous 72-hour run is a separate stage.
