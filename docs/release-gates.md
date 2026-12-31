# Fast path to a real TernScript 1.0

> Historical planning document. The current grouped RC.1 acceptance and beta.5 evidence are in [rc1-release.md](rc1-release.md). Dana deferred the 72-hour official soak; the completed beta.5 one-hour gate is not equivalent. Open scope and independent-review requirements remain explicit.

Version numbers are checkpoints, not progress percentages or release
requirements. Dana's direction: ship as soon as quality permits, keep
syntax easy to learn, storage tiny, execution fast and security sound.
Focus on whole working user journeys rather than arbitrary alpha churn.

| Gate | Alpha.65 verified local evidence | Still required |
| --- | --- | --- |
| Language/compiler correctness | Native Linux + Wasm, bounds, directly nested copyable types, affine Text/List, typed contracts, public nominal record imports, structured cooperative async branches/loops | Generalized typing/heap ownership/MIR and diagnostic coverage as required by spec; adversarial parser/type tests and deterministic builds |
| Frontend + backend | Real compiled Wasm components, browser CRUD, escaped SSR/SSG, typed JSON | Production deployment, robust app lifecycle/case coverage; bounded routed hydration verified |
| Data | Embedded transactional SQLite; scoped PostgreSQL/MariaDB/Redis/MongoDB/Firestore drivers, safe local authenticated Firestore read | Broader verified SQL/NoSQL operations and nonfatal gateway semantics, documented safe auth/transaction scope, authorized cloud project verification |
| Concurrency + auth | Bounded parallel transport/serial callbacks, private bearer/TLS and admission/fuel; typed contextual cooperative tasks, scoped TLS principals and per-user quota | General safe async/concurrency, production identity lifecycle and wider authorization, safe deployment and resource isolation; bounded scoped local TLS subset verified |
| Footprint | Core prebuilt ZIP around 1.5 MB, opt-in compact runtime and exact shared-object archive pool; 15 equivalent linked executables per pool, representative local A/B | Representative application and clean-install measurements, no regression budget breach |
| Tooling/platform/release | CLI/LSP/local lock, offline native Ed25519 package verification, sources/SBOM/checksums; actual Windows core/memory/Unicode preview, newer cross PE; 24 Windows cross-linked PE examples, ARM64 17 emulated ELF runs + signed package; 174 actual Chrome/WebKit checks | Remote registry, trusted release key, actual full Windows/macOS/ARM target and toolchain CI, guides/installers, reproducibility |
| Quality gates | 202 Rust tests (1 pre-existing ignored), full Linux integration and 174 browser checks; 82 dependency snapshot scan with 0 advisory/warnings; 30-minute rehearsal 20,662 requests, 0 errors and 15 restarts | Fixed-candidate representative 72h stability/durability/load, independent security review, no unresolved critical/high findings, release compatibility evidence |

Prioritize features that unblock a usable application and the critical
release gates. Keep production-ready claims tied to verified supported
platforms and capabilities. Do not remove user-required capabilities from
scope without discussing the tradeoff. Alpha checkpoints may be grouped
where coherent; run affected test suites immediately and a full prior
regression on each bundled release checkpoint. Rehearse the soak now,
then run the representative final-candidate soak on an unchanged eligible
candidate while independent review, deployment docs and target CI proceed.
No shortcut to the required actual elapsed 72 hours.

Dana explicitly prioritized broad device access at 17:47 WIB; see docs/platform-design-alpha57.md. Windows native is the first portability priority after the measured footprint milestone.

Platform gate priority: native Windows developer CLI without WSL, then
Linux ARM64/macOS and mobile developer paths; actual platform execution
required. See docs/platform-design-alpha57.md.
