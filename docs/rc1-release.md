> Update, 2026-12-31: the physical Windows [snapshot repair evidence](rc1-windows-snapshot-repair.md) is available. The prior one-hour Linux result belongs to the preceding exact RC.1 commit, and does not certify this new source tree.

# TernScript 1.0.0-rc.1 — one grouped release candidate

Dana requested that all five final checks remain within a single RC.1 milestone. Dana additionally requires the same one-command website workflow on both Linux and Windows: `ternscript new myweb --template fullstack`, `cd myweb`, `ternscript dev .`. Fix any failed checks within this milestone; no extra RC number is needed merely for an internal fix. Every changed candidate must be tested again and only the exact tested private commit may be promoted to main. This is not stable 1.0.0 or a certification.

## Previous verified baseline (not RC.1)

- Beta.5 source: `820deaeee28480fc7f8d043c20af7800900e8512`; tree `e5815bdc60f59217469c9ccbb7ccc431ebf0a4f4`.
- Continuous local stress retry started 2026-12-30 15:13:22 UTC, completed at 16:13:22 UTC. 3,600.093 actual seconds, 6,331,935 completed requests, 32 clients, 4 native workers, 699 successful planned restarts, zero errors, 7,659,520 B max backend RSS, 12,328 B max store, final SQLite integrity and exact snapshot. The interrupted first run does not count. The separate official 72-hour soak is deferred, not equivalent or claimed complete.
- Exact candidates: Linux CI run 52770096340, Windows run 52770096290, RustSec run 52770096260 all passed; 257 Rust tests passed, one pre-existing ignored. Verified Docker: 600 checked SQLite reads at 12 concurrent clients, zero errors, 934.3 req/s, p95 18.04 ms, whole-service cgroup peak 39,911,424 B including cache. Backend RSS and whole-container memory are distinct.
- Real Windows native CI tested scoped PostgreSQL, MariaDB, MySQL, MongoDB, SQLite and Firestore emulator; Windows Redis and Firebase cloud HTTPS fixture tests do not establish live service coverage. Prior Linux real connector evidence and Vercel Hobby Preview are separately documented in beta.2–beta.4. Railway Docker adapter verified, not the live external Railway platform.

## RC.1 acceptance (pending for the new exact candidate)

| Check | Required evidence |
|---|---|
| 1. Compiler, runtime, and databases | Full exact locked Rust and negative test suite, actual native and Wasm reference programs; scoped real database operations on supported CI platforms. Confirm default bounds and no unexplained regression. |
| 2. Native installation | Clean Linux and Windows installs, version and project smoke, independent older/RC versions, checksums, no-overwrite and malformed inputs. Windows x64 CI execution is actual Windows, not WSL; physical devices remain distinct. |
| 3. Deployment and real app | Actual native Todo CRUD, typed browser/Wasm and persistence, Docker nonroot native application and restart/authorized requests, Vercel/Railway/Docker starter artifacts with exact source commit. Existing hosted Preview evidence must be labeled by version; do not claim new external deployment unless actually verified. |
| 4. Security, documentation, packages | Pin source/tree and build provenance, audit locked Rust dependencies, defensive tests, exact artifact manifests, clear compatibility/limitations and no unsupported production claim. Internal testing is not an independent security audit. |
| 5. Remaining release-blocking bugs | Investigate and fix reproducible defects within RC.1, rerun affected/full gates for the final exact commit. Record residual unsupported scope and any failed/unavailable gates explicitly. Verify a bounded real elapsed stress run for the frozen candidate if applicable; no fabricated soak, platform certification or unlimited-concurrency guarantee. |

The project aims at simple full-stack development and very small resource use. Native Linux x86-64 and Windows x64 are the current target tests. Physical ARM/macOS/iOS/mobile, broad async and unrestricted ownership, full public multi-tenant infrastructure and every SQL/NoSQL product are not certified. Independent security review and the deferred 72-hour production soak remain outstanding for broad production claims. The stable release decision requires explicit evidence for its supported scope; RC numbering is not approval to waive a gate.

## Installation notes

For native Linux x86-64 use the trusted exact developer profile plus its complete SHA256, system LLVM 19, C linker and Python installer; optional Wasm compilation needs wasm-ld. Install into an existing private mode-0700 version root with the release's `scripts/install_local.py`. Native Windows x64 uses the trusted release ZIP, `install-windows.ps1` and separately pinned LLVM-mingw 19.1.7; `activate-windows.ps1` changes only the current PowerShell session. Old alpha/beta packages remain installable where previously supported; RC versions are a separately bounded `1.0.0-rc.N` identifier, not stable `1.0.0`. Never use a historical binary in `dist/` as the new RC executable.

## One-time native development setup

- Linux: verified developer compiler/runtime and LLVM 19/linker, Node for local development. Windows: install the verified backend developer ZIP, activate the pinned LLVM-mingw 19.1.7 and a separately extracted Wasm-capable toolchain, and put Node on PATH once. The optional WASI SDK 26 Windows archive is LLVM 20.1.8, pinned to official release SHA-256 `dd624e5bfaefb26cbcedd5334f1fe70f1c588b5b1f3972ae3968e3e12c66a555`. It is not bundled in the small developer ZIP; a matched LLVM 19.1.7 Wasm compiler/linker remains allowed.
- `ternscript new my-web --template fullstack` generates frontend, backend, typed contracts, a dev config and README. `ternscript dev .` uses only the generated fixed loopback/notes config when all manual grants are absent and creates or opens an owner-private local store. The manifest must allow exactly the static listener and named notes store; additional permissions require explicit operator grants. No source files are overwritten, no cloud deployment or public listener, no Git clone of the compiler per application. Direct native executions still require explicit grants.
- Windows dev holds private generated snapshots and puts its Node supervisor/native child into a kill-on-close Job Object before spawning the backend. Unknown files are not recursively removed. Test actual installed Windows compiler, native SQLite/Wasm and restart, not merely cross-compilation.
