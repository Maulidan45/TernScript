# Changelog

## 1.0.0 (scoped release build)

- Recognize the exact stable identifier in Linux and Windows offline installers, retaining archive integrity and non-overwrite checks.
- One-time Windows setup with a native launcher and pinned portable development toolchains; no per-project installation or WSL.
- Preserve the physical Windows NTFS snapshot repair and local verified feature boundaries. Release artifacts require separate exact-candidate verification.

## 1.0.0-rc.1 (candidate)

- Repair native Windows snapshot publication: verify full NTFS file identity and normalized handle name, use a pinned directory-relative rename with a fully initialized UTF-16 buffer and verified canonical-name fallback, and retry only bounded transient contention. Never accept a substituted identity or report success after ambiguous publication. Physical Windows: eight full-stack runs (216 checks), three induced file-lock recoveries, and byte-identical substitution denied; local Linux 257 Rust tests passed. See [snapshot repair evidence](docs/rc1-windows-snapshot-repair.md).

- Consolidate the five final checks into one release-candidate milestone, with no new language syntax.
- Accept bounded RC identifiers in native Linux and Windows installers and Windows process-local toolchain activation without weakening manifest or non-overwrite guards.
- Verify installation of the exact compact Linux deployment package in CI, with negative version/manifest cases and real native execution.
- Share full-stack template generation across Linux and native Windows, add the local-only starter dev configuration and bounded persistent notes store, Windows job-scoped supervisor and Wasm SDK 26 option; verify the actual installed CLI workflow.
- Record the previous successful beta.5 evidence and document remaining limits; RC.1 verification is pending until the exact candidate passes.

## 0.1.0-beta.5 (candidate)

- Stress-hour freeze supports independently verified GitHub source ZIP provenance in addition to an exact clean Git checkout, with strict full-tree/hash validation. Official 72-hour soak remains a separate exact Git checkout gate; a 1-hour stress pass is not equivalent.
- Test fixture startup avoids competing Firestore emulator ports and allows a bounded retry only for explicit startup bind conflicts. Actual Docker notes example supports a bounded reference workload and reports whole-container memory under 600 checked reads. Exact beta.5 CI and one-hour stress subsequently passed; see RC.1 acceptance notes.

## 0.1.0-beta.4

- Gateways reject wrong bearer credentials before consuming native connection budget, use an absolute body/upstream deadline and reclaim client slots on disconnect. Real isolated SQLite deployment workload and adversarial regressions added. Internal security review only, not independent certification.

## 0.1.0-beta.3

- Portable source deployment starter for Vercel, Railway and Docker; trusted complete archive digest, strict selected runtime archive closure, build-time manifest checks, and no compiler installation on the developer's own computer.
- Current-process Windows toolchain activation, explicit trusted LLVM paths, no administrator or global PATH modification. Actual beta.3 acceptance gates pending.

## 0.1.0-beta.2

- Native Windows backend and persistent SQLite on NTFS; actual Windows PostgreSQL, MariaDB, MySQL, MongoDB and Firestore emulator integration passed. Redis Windows and cloud Firebase HTTPS use isolated protocol fixtures; Linux engine integration passed.
- Shared strict Windows credential file guard, bounded database operations, selected optional driver DLLs, exact real Windows developer archives. This beta does not establish production readiness.

## 0.1.0-beta.1 (candidate)

- Explicit finite long-run route table lifetime with graceful shutdown and unchanged legacy bounds.
- Deployment gateway forwards only exact opt-in; installers recognize beta identifiers.
- Real local cap/idle/shutdown regressions added.

## 0.1.0-alpha.81
- Repair Linux Git checkout ownership verification with only the exact runner checkout trusted.
- Repair Windows compiler example portability and private direct Clang outputs; preserve owner-only ACL and non-overwrite publication. Make native CI failures fatal.
- Add a frozen one-hour high-concurrency local stress mode; distinct from the cancelled 72-hour soak.
- Record actual read-only Firebase ID token validation on protected Vercel Preview from alpha.80.

## 0.1.0-alpha.80
- Add locally generated Vercel Container (beta), Railway and Docker deployment contexts with native executable, Wasm UI, bounded runtime gateway and operator-only bearer.
- Reject SQLite stores on stateless Vercel; require explicit private persistent volume with Docker/Railway. Firestore cloud configuration is preview-only.
- Soak gate deferred by user; no 1.0 or remote deployment claim.

## 0.1.0-alpha.1
- Initial scalar language and native LLVM compiler for Linux x86-64.
- WebAssembly target with restricted scalar I/O host.
- Checked arithmetic; static monomorphic function type inference.
- CLI, JSON AST/symbols/context, diagnostics, conformance and cross-target tests.
- Not a production release.

## 0.1.0-alpha.2
- Fixed arrays and nominal value records with checked indexing, copy semantics.
- Project-local modules, public/private functions, std.math.
- Optional HTTP loopback server, in-memory prepared SQLite, limited Wasm DOM/event host.
- Native/Wasm regression tests, vendored dependencies, actual runtime tests.
- Not production-ready.

## 0.1.0-alpha.3
- Scalar Option/Result, exhaustive match and safe active payload access.
- Affine Owned<T> stack cells, explicit move/read/write, lexical borrow and control-flow ownership checking.
- Transitive effect metadata, strict TOML capability grants, compiled HTTP port allowlist.
- Typed no-argument HTTP route callbacks with optional SQLite access.
- assert and native language test command, unsigned Cargo SBOM.
- Still experimental; no production certification, async runtime or general heap ownership.

## 0.1.0-alpha.4
- Native LLVM-lowered structured async timer/channel state machines with bounded scheduler, FIFO backpressure, deadline cancellation and deadlock status.
- Typed numeric-path HTTP API with Response, validated JSON and dynamic Int/one-field JSON object.
- Wasm component functions with safe DOM creation, instance-local reactive Int signals and lifecycle disposal.
- Additional negative conformance and runtime tests; updated vendored dependencies and unsigned lock-derived SBOM.
- Experimental, not stable 1.0.0; no general asynchronous network I/O, TLS, browser framework certification or production soak.

## 0.1.0-alpha.5
- Token-preserving formatter, conservative linter, stdio LSP with diagnostics, completion, typed hover, formatting and symbols.
- Offline direct local dependencies, exact SHA-256 lock/verified source snapshots, deterministic local package archive pack/install/list/lock/remove.
- Local unpublished VS Code VSIX, syntax grammar and dependency-free LSP client.
- Build protects manifests and locks. Expanded tests and lock-derived dependency inventory.
- Alpha, not 1.0 or production-certified.

## 0.1.0-alpha.6
- Native heap-owned UTF-8 Text, lexical immutable/mutable borrows, explicit move and independent clone.
- Deterministic compiler-inserted resource cleanup on lexical exits, early returns, loops and variable reinitialization.
- Bounded checked Rust handle registry; native combined runtime, effect reporting, lint mutation tracking and editor completion/highlighting.
- Consuming synchronous Text parameters and returns, typed resource-instruction plan consumed by LLVM lowering, machine-readable Text IR in context output.

## 0.1.0-alpha.7
- Typed GET/POST JSON route contracts, exact numeric/boolean record request validation, compiler-emitted scalar/record/array/Option/Result responses.
- Deterministic JSON Schema export via contracts/context commands and checked browser/Node host client.
- Replaced prior HTTP parser/runtime transport for all routes with bounded one-request HTTP/1.1 loopback TCP host; strict duplicate/framing checks, fixed buffer caps and read/write deadlines.
- Actual native client/server, malformed-input, deadline, resource-budget, legacy and existing runtime regression tests.

## 0.1.0-alpha.8
- Named SQLite persistence with explicit manifest/operator directory capability, 4 MiB checksummed image, private directory-relative no-follow I/O, single-writer lock, synced snapshot replacement.
- Transactional consecutive versioned migrations, checksum identity, protected metadata, rollback and idempotence.
- Prepared two-Int SQL bindings, persistent typed counter example, live client requests survive restarts.

## 0.1.0-alpha.9
- Compiler-checked frontend API grants from exported backend schemas, typed Wasm scalar request/response ABI and local completion callbacks.
- Host same-origin explicit grants, bounds, cancellation, timeout, pending state, stale token/disposal protection, no redirects.
- Controlled integer input and enabled-state UI builtins; local same-origin proxy + persistent counter full-stack Wasm/native reference.
- Real Node/Wasm/live proxy/native/DB integration and GET/mixed Float/Bool/Int ABI checks.

## 0.1.0-alpha.10
- Nested copyable record fields and scalar/nominal record Array/Option/Result items, forward definitions plus exact layout/size/depth/node constraints.
- Checked chained field/index mutation, value-copy semantics, nominal record module signatures and remapping; native and Wasm.
- Recursive typed native JSON response serialization and schemas. Explicit per-value/per-function slot and contract expansion caps.

## 0.1.0-alpha.11
- Recursive typed numeric/bool request and Wasm client value ABI across records, fixed arrays and Option/Result.
- Deterministic bounded flatten/unflatten with tags and zero inactive words; compiler/host independently validated metadata word counts.
- Strict recursive JSON duplicate key/shape/int range/precision validation, including JS checked-response parser and native legacy static JSON guard.
- Actual nested POST and two Wasm callback operations against native server, malformed request and ABI metadata negative tests.

## 0.1.0-alpha.20
- Optional fixed 1..8 concurrent transport workers; default serial. Strict operator setting and bounded connection/event lifecycle, independent TLS/read/write phases, serial application callbacks.
- Parallel TLS/bearer and durable note concurrency regression, slow client comparison and worker saturation tests.

## 0.1.0-alpha.21
- Native dynamically allocated List<Int>, explicit ownership/move/borrow/clone, checked get/set/push/pop/clear and capacity tracking, resource IR and memory.list effects.
- Compiler/lint/LSP syntax support, native example, bounds and direct ABI adversarial tests. Wasm unsupported for lists until real host implementation.

## 0.1.0-alpha.22
- List<Int> WebAssembly target and host runtime, exact signed64, capacity quotas, foreign/stale handle rejection, per-invocation cleanup and trap disposal.
- Native/Wasm differential and forged import tests, actual compiled list UI events and pending API cancellation; list UI demo.

## 0.1.0-alpha.23
- Concise variadic List<Int> constructor, builtin len(v), checked v[i] and v[i]=value, Option<Int> try_get/try_pop. Existing native/Wasm ownership and bounds maintained.

## 0.1.0-alpha.24
- List<Float> and List<Bool> with distinct kind-preserving affine type/loan semantics, typed raw i64 ABI, exact Float bits and Bool word checking, native/Wasm parity, shared quotas and old Int ABI compatibility.

## 0.1.0-alpha.25
- ternscript dev [PROJECT] [--port PORT] builds native backend/Wasm frontend and launches local supervised same-origin development origin. Fixed asset snapshot, generated contract check, operator grants and strict bounded proxy. Actual Wasm note save/reopen, route/Origin and owned process lifecycle tests.

## 0.1.0-alpha.26
- Optional global native HTTP admission rate and burst, shared across serial/parallel transport, with fixed 429/Retry-After before callback.
- Optional fail-closed deterministic handler fuel, native LLVM charges at function/statement/iteration entry, exact reset, fixed exit76 on exhaustion.
- 159 Rust and 111 focused live admission/fuel checks. This is a development checkpoint, not public production CPU isolation or stable 1.0.

## 0.1.0-alpha.27
- Native std.fs.read_text: explicit literal root grant and operator allowlist, anchored private file read, fresh affine Text and transitive restrictions.
- Real file processing example and LSP native file capability; Wasm Text is not incorrectly flagged as native-only.

## 0.1.0-alpha.28
- Native std.io arg_count/arg/read_stdin, independent explicit root/operator grants, bounded UTF-8 and affine Text.
- Raw argument forwarding via run --, actual native CLI examples, effect restrictions and LSP support.

## 0.1.0-alpha.29
- Native strict bounded JSON parser and pointer queries on borrowed Text; exact typed retrieval, string quote and real example.
- Shared internal tern-json-core parser used by HTTP and std.json; no new external dependency. LSP and typed resource IR support.

## 0.1.0-alpha.30
- Strict bounded std.json Wasm host, same typed query/quote API, BigInt signed64 and native float_roundtrip; no whole-document JSON.parse or ambient grant.
- Real Wasm JSON viewer, differential numeric/structure and forged ABI tests, consistent LSP.
- Actual sandbox-enabled headless Chrome JSON viewer and persistent full-stack notes roundtrip verified under browser CSP; optional real-browser test harness.

## 0.1.0-alpha.31
- Real full-stack Todo application and dashboard: bounded eight-slot persistent data, exact mixed routes, native and Wasm application code, create/read/update/complete/reopen/delete.
- Direct HTTP/SQLite, compiled Wasm and actual Chromium browser flow with durable restart, literal data and CSP; source and screenshot included.

## 0.1.0-alpha.32
- Init/no-overwrite scaffolding, local add/remove/update, actual typed doc and local integrity audit, strict duplicate-free lock/archive.
- Native pure computation benchmark, bounded supervised real measurements, dedicated concurrent HTTP benchmark server.

## 0.1.0-alpha.33
- Explicit managed native/Wasm build outputs per source/profile, private indexed directory, bounded exact content/mode validation, dry-run and non-recursive safe clean.
- Local no-follow checks, strict duplicate-free index, cooperative lock, no-clobber new artifact publication and fail-closed partial-state behavior.

## 0.1.0-alpha.34
- Wake-driven active parallel dispatcher with bounded worker-channel timed receive rather than fixed dispatch/completion sleeps; idle listener still polled.
- Real repeated local before/after checked HTTP measurements and expanded exact-cap/uneven-burst lifecycle testing for every parallel worker count. Same serial application-thread and transport/grant semantics.

## 0.1.0-alpha.35
- Opt-in scoped Linux SIGTERM/SIGINT graceful server shutdown: stop accepting, drain previously accepted serial/parallel request sockets, join workers, retain authentication and application effect checks, restore previous signal dispositions.
- Raw socket EINTR retry under unchanged absolute deadlines, strict configuration, verified real process signal/slow HTTP and TLS/natural cap/restored disposition tests.

## 0.1.0-alpha.36
- One-command full-stack persistent notes starter: native typed TernScript HTTP/TernDB, compiled Wasm/TernUI frontend, manifest grants and compiler-generated exact contracts.
- Optional canonical backend port, private exclusive creation of fixed files, generated README and no automatic runtime/database grant or server startup; prior basic/init behavior preserved.
- Dev integration regression now uses an actual newly generated project, plus actual generated browser starter regression.

## 0.1.0-alpha.37
- Restricted static-site generation from actual compiled native TernScript data renderers: exact bounded strict JSON, deterministic multi-page escaped HTML, local relative navigation and fixed CSS.
- 64KiB stdout cap, nonblocking bounded child supervision with 10s timeout, cleared environment/stdin, conservative pure-effect policy, no overwrite or automatic deployment.

## 0.1.0-alpha.38
- Restricted native dynamic SSR GET_PAGE routes using synchronous checked owned Text handler and shared strict escaped page renderer (same SSG output).
- HTML media type and fixed CSP-hashed stylesheet, no authored markup, bounded data/response and generic failure; existing JSON route/transport behavior preserved.
- Export HTML content type explicitly, deny binding HTML to JSON-only Wasm and JS client or JSON-only dev proxy; actual TLS/bearer and browser tests.

## 0.1.0-alpha.39
- Real native/Wasm exact scalar Text conversion from Int/Bool, bounded canonical parsing to Option<Int/Bool>, and ASCII trim; preserved ownership, checked ABI and no ambient grants.
- Actual parsed Option results sent through typed HTTP into compiled Wasm; SSR shows native formatted numeric request ID. Tested beginner examples included.

## 0.1.0-alpha.40
- Unified loopback dev supports mixed native GET_PAGE HTML and typed JSON contracts alongside a compiled Wasm frontend; ordinary HTML navigation, not JSON binding or hydration.
- Exact upstream status, media, unique content type/CSP, fixed SSR policy validation and strict response forwarding. Existing grants, origin/route/budget/lifecycle checks preserved.
- Real hybrid persistent notes demo and browser navigation/reload, typed JSON/SRR shared durable store, long note bounded display.

## 0.1.0-alpha.41
- Optional first PostgreSQL native scalar query connector with loopback
  verify-full TLS, SCRAM test server, independent manifest/operator grant,
  lazy libpq v5, one bound Int parameter, strict single-row integer result.
- Synchronous native standalone only; writes, connection pooling,
  external hosts, HTTP integration and NoSQL remain future checkpoints.
- Byte-level compiler, application and browser asset measurements;
  distinguish shared toolchain/runtime libraries from compiled output.

## 0.1.0-alpha.42
- Optional separate native Redis key-value driver; first real NoSQL backend.
  Fixed verified TLS localhost, exact namespace manifest/operator grant,
  restricted ACL credentials, bounded RESP2 AUTH/SET/GET/EXISTS for Int.
- No HTTP, async, SQLite/PostgreSQL mixture or remote hosts in this alpha.
- Selective prebuilt distribution profile tool; no unused runtime archives
  need be installed for a core-only or Redis-only project.

## 0.1.0-alpha.43
- TernUI set_classes literal scoped class assignment, independent host
  validation and strict UI grant; safe ordinary utility tokens only.
- Actual Tailwind CSS 4.3.5 precompile using explicit TernScript/HTML sources,
  minified static CSS, TernScript Wasm reactive counter example, no CDN or
  Tailwind runtime. Real Chrome style/interaction/size tests.

## 0.1.0-alpha.44
- PostgreSQL prepared single command and affected count, additional write
  grant, restricted-role real tests and explicit transaction behavior.
- First standalone MariaDB scalar integer connector using lazily loaded
  exact Connector/C ABI and verified loopback TLS; optional separate
  runtime archive. Not yet a full MySQL/MariaDB write/parameter driver.
- Private CLI build/test temporary cleanup on normal and explicit failure
  exits, without scanning or deleting unrelated directories.

## 0.1.0-alpha.45
- MariaDB true prepared scalar queries and parameterized integer commands,
  explicit write effect/manifest/operator grant and affected counts.
- Validate SELECT-only query prefix and result shape before execution; restricted role and real
  transaction tests, preserving strict TLS pin and bounded I/O.
- Official MongoDB 7.0.50 + C driver 1.30.4 real TLS/auth/BSON feasibility;
  no MongoDB TernScript connector shipped in this checkpoint.

## 0.1.0-alpha.46
- Optional actual native MongoDB 7.0.50 connector via pinned official C
  driver 1.30.4, TLS/SCRAM, strict scalar BSON read/existence/new insert,
  independent database/write grants, fixed loopback and absolute timeout.
- No embedded MongoDB driver dependencies for unrelated apps; isolated
  prebuilt profile. No Firebase production connector or full CRUD claim.

## 0.1.0-alpha.47
- Actual optional Firestore 1.19.8 local emulator native connector via lazy
  pinned libcurl 8.14.1, strict signed64 JSON read/existence/new insert,
  explicit demo-only opt-in and write grants, bounded no-redirect transport.
- No Firebase account/production connection or token mode; the emulator
  special owner admin bypass is intentionally local-development only.

## 0.1.0-alpha.48
- Separate Firestore cloud HTTPS transport, explicit project, Firebase
  ID token vs IAM OAuth mode, protected rotating token file, write grant.
- Fixed production URL, CA/hostname verification and TLS>=1.2; no
  emulator fallback, proxy/redirect/ambient ADC. Controlled local TLS
  fixture only, no actual Google account/project validation.

## 0.1.0-alpha.49
- Actual MongoDB and Firestore conditional update/delete, expected previous
  value, independent delete authorization, no upsert/multi-delete/retry.
- Actual Bool typed document read/insert/update/delete and compiler Bool
  ABI, strict Int/Bool type isolation, Mongo binary collation and BSON
  exact-document mutation filter.
- Firestore single-write Commit with updateTime, verified real emulator
  stale races; controlled HTTPS fixture for cloud wire, no live auth.


## 0.1.0-alpha.54
- Reusable private Int-context async groups, explicit deadline variant,
  per-instance exact copied context persisted across top-level awaits.
- Shared scheduler for original and contextual ABI; checked descriptor
  counts, callback/slots, bounded entry allocation and prior effect guards.
- Local example and selective task developer profile.


## 0.1.0-alpha.55
- Explicit TLS-only scoped native user routes, typed server principal
  callback argument, named exact method/prefix grants, private bounded
  unique-token table, independent per-user quota before global admission.
- New root/operator grants, protected contracts, legacy route compatibility.
  Example uses explicit SQLite composite owner key; no automatic row policy.


## 0.1.0-alpha.56
- Optional reproducible compact Rust native runtime build profile; no
  change to language syntax, runtime source, capabilities or safety checks.
- Optional exact object-deduplicated GNU thin archive all-runtime profile,
  plus compact variant; verified relocation and byte-identical outputs
  against same-profile ordinary archives.
- Lossless solid full archive transport, exact per-file verification.
- Measured archive/application/RSS/latency comparisons and isolated
  developer packages. Keep speed-oriented runtime default.


## 0.1.0-alpha.57
- Native Windows x64 core preview with Rust frontend, target-specific CRT
  diagnostic ABI, private Win32 DACL/handle workspace and exclusive new
  outputs, explicit pinned native and Wasm toolchain configuration.
- Windows core cross-build and eight real TernScript PE cross-link proofs;
  actual Windows execution/CI still pending. Unported native runtime
  effects are denied. Linux native/Wasm entry and behavior preserved.


## 0.1.0-alpha.58
- Bounded offline browser editor/checker/evaluator using actual Rust
  compiler frontend in Wasm, source export, persistent isolated Worker
  with fuel/memory/time bounds and no networking.
- Windows native memory Text/List/JSON previews and compatible static
  runtime; pure memory effects only, unsupported file/IO/task/HTTP/DB
  guarded. Statically link unwinder, verified PE system DLL closure.
- Real Chrome/WebKit Linux tests and Windows PE cross-link evidence.
  Prior alpha.57 native Windows frontend check verified by user; actual
  Windows build/run and mobile device tests remain required.

## 0.1.0-alpha.59 (development)
- Windows fused memory/IO/task static archive; explicit bounded Unicode arguments, stdin permission, cooperative tasks; unsupported FS/HTTP/DB remain denied.
- Linux ARM64 LLVM target initialization and host-specific Wasm linker fallback.
- Actual OS/device verification remains outstanding.

## 0.1.0-alpha.60 (development)
- Windows scalar and dynamic Text Unicode console output corrected, confirmed on actual Windows. Redirected UTF-8 bytes and C/Rust stream order checked by staged tests; full real Windows suite pending. Native Windows IR target triple matches clang.
- Preserve small standalone native output with embedded Unicode bridge and no shared console code page mutation.

## 0.1.0-alpha.61 (development)
- Opt-in Unix readiness wake-up for the bounded native HTTP dispatcher;
  prior default preserved, real TLS/auth/DB/Firestore/Todo checks on both paths.
- Compiler structural expression height bound and separated call-family
  checking/lowering frames, reproducing and correcting debug stack overflow;
  structured mutation corpus and native/Wasm baseline parity tests.
- Actual Windows read-only NTFS preview evidence (not yet integrated, pending
  race review); current Windows release capability still denied.

## 0.1.0-alpha.62 (development candidate)
- Exhaustive package capability grant policy in resolver and archive validation; exact numeric versions.
- Native Linux pinned Ed25519 signed-package verification and installation without external signer or interpreter on the installing machine; exact authenticated snapshot and existing root grant/lock rules.
- Prior alpha.61 30-minute stability rehearsal passed (20,662 requests, 0 errors, 15 restarts); 72-hour final gate remains.
- No production signing key, independent audit or stable 1.0 claim.

## 0.1.0-alpha.63 (development candidate)
- Explicit public nominal struct exports and qualified annotations/constructors across project modules and locked packages. No private or transitive type name exports, identity preserved across aliases and nested copyable layouts.
- Native Windows preview basic `new` / `init` scaffold with pinned local directory handles and exclusive output creation. No WSL/LLVM required to scaffold. Actual Windows execution pending; fullstack development remains Linux-only.
- No stable 1.0 claim.

## 0.1.0-alpha.64 (development candidate)
- Conditional and Option/Result match suspension in native structured tasks, scalar persistent frames, exact branch continuation and independent group contexts.
- Direct native async while/range with mandatory cooperative backedge yield, once-evaluated range bound, explicit frame/state budgets and absolute cancellation. Sync helper loops, recursion, borrowed-scope suspension, array iteration and blocking/owned effects remain denied.
- No general future, physical Windows/ARM certification, independent audit or stable 1.0 claim.

## 0.1.0-alpha.65 (security remediation candidate)
- Update serde_json 1.0.157, rusqlite 0.41.0 and libsqlite3-sys 0.39.1 (SQLite 3.54.1), Rust 1.89.0 and re-vendored pinned dependency graph.
- Replace unmaintained rustls-pemfile with maintained rustls-pki-types 1.16.0; retain recognized-section policy, bounded CA lists and exactly one server private key.
- Adapt mutable SQLite hook and serialization APIs; propagate progress/authorizer/limit configuration failures, verify defined runtime limit caps.
- Lockfile advisory scan only; no stable 1.0 or independent audit claim.

## 0.1.0-alpha.66
- Explicit synchronous Ref/MutRef heap parameters and scoped reborrows for Text and typed scalar Lists, with frozen parent, no owner transfer or loan escape.
- Targeted native/Wasm verification: 79 borrowed helper and 41 reborrow operations. Full source/dist and cross-platform regression passed; actual target-device tests and independent security review pending.

## 0.1.0-alpha.67 (development candidate)
- Explicit owning Option for Text and typed scalar List. Contextual constructors, consuming match, typed zero-handle representation and deterministic cleanup.
- Typed resource CFG independently validates option transfers, exact joins, loops and cleanup; ordinary heap owner and codegen paths remain separate. No generalized MIR or stable 1.0 claim.
- Fresh workspace 220 Rust tests passed (1 pre-existing ignored); 90 source gates, dist regression, 174 actual browser preview checks, 26 Windows PE cross-links, 19 ARM64 QEMU executions, 8 isolated package profiles and pinned dependency audit passed. No full target-device or 1.0 certification.

## 0.1.0-alpha.68 (development candidate)
- Explicit owning Result for scalar and owned Text/List payloads, one or both owning.
- Tagged typed payload fields, deterministic transfer/cleanup, independent typed resource CFG.
- Verified 230 Rust tests, 90 source gates, exact distribution post tests, 27 Windows x64 PE cross-links, 20 ARM64 QEMU executions and 8 isolated developer packages. No physical platform or stable 1.0 claim.

## 0.1.0-alpha.69 (development candidate)
- Bounded recursive owning variants, typed CFG nesting and recursive cleanup.
- 236 Rust tests, 90 source gates, exact distribution post, 28 Windows PE cross-links, 21 ARM64 QEMU executions, 8 isolated developer profiles verified. Physical platforms and stable 1.0 remain unverified.
- Known stress harness issue: one existing List capacity test intermittently times out on byte-identical alpha.68/69 Wasm, even in baseline-engine diagnostics. Full List semantics checked with opt-in diagnostic engine mode; default regression retained. See docs/list-engine-alpha69.md.

## 0.1.0-alpha.70 (development candidate)
- Explicit owning nominal structs, complete consuming unpack, typed resource CFG and deterministic recursive cleanup.
- 243 Rust tests, 90 source gates, exact distribution post, 30 Windows PE cross-links, 23 ARM64 QEMU executions and 8 isolated developer profiles verified. The full default Node List suite passed in this run; the prior intermittent stress timeout remains documented and requires further stability evidence. Physical platforms, independent audit and stable 1.0 remain unverified.

## 0.1.0-alpha.71 (development candidate)
- Node Wasm CLI reports faults with natural shutdown, no process.exit.
- 300 repeated default-engine List stress traps (100 stage/100 exact target/100 dist post) and 18 other CLI outcomes, 243 Rust tests, all 90 source gates and distribution verified. No production claim.

## 0.1.0-alpha.72 (development candidate)
- Read-only native Linux/Windows CLI capability doctor with stable JSON.
- Exact Git blob/vendor checksum recovery verifier and cross-platform byte preservation.
- Correct explicit Rustup/Cargo paths in Linux CI and vendor checkout verification on both platforms.
- 245 Rust tests, 90 source gates, 128 distribution artifacts, 8 isolated packages and 200 default-Node stress executions passed. Private push and recovery proof are separate verified operations.

## 0.1.0-alpha.73 (development candidate)
- Bounded copyable aggregate async locals and match bindings across native suspension, with existing 256-word payload and runtime ABI.
- Exact async frame plan shared with lowering; owning/borrowed or blocking I/O frames remain denied.
- 246 Rust tests, 91 source gates, 130 distribution artifacts, 8 isolated installation profiles; native aggregate async frame and all previous regression gates passed.

## 0.1.0-alpha.74 (development candidate)
- `await task.recv_for(channel, timeout_ms)` returns typed `Option<Int>` with bounded timer table, FIFO, zero timeout, and group deadline precedence.
- Capability checks, LSP completion and unchanged existing task descriptor layout; no general async I/O or heap suspension.
- 250 Rust tests, 92 source gates, 132 distribution artifacts, 8 isolated installation profiles; native timed receive and all previous regression gates passed.

### Alpha.74 gate 1 integrated development
- Add deadline-bounded `task.send_for` Boolean and typed direct Text/List frame cleanup under owned runtime descriptors, legacy scalar ABI unchanged.
- Add explicitly granted Linux async private-file integer reads with a fixed maximum of eight jobs/workers, timeout/cancel and no pooled late-result leak.
- Preserve fail-closed unsupported async scope and transitive synchronous I/O denials. 254 Rust tests, 95 source gates, 138 distribution artifacts, 8 isolated installation profiles and 34 PE/28 QEMU checks passed. Supported gate 1 foundation verified; no general async network/DB claim.

## 0.1.0-alpha.75 (development candidate)
- Native loopback embedded Wasm and typed JSON reference app; no Node runtime proxy.
- Bounded standalone TLS PostgreSQL prepared Text parameters/results.
- Offline Linux TernDB backup/restore CLI with exclusive/ shared locks, integrity checks and new destinations only.
- Strict finite Text to Float conversion on native and Wasm.
- Supported scope verified: 254 Rust, 98 source, 141 dist, 8 install profiles. No stable production claim.

## 0.1.0-alpha.76 (development candidate)
- Offline versioned user-local installation with trusted ZIP SHA256, strict paths, bounded extraction and no-overwrite publication.
- Selective native fullstack developer profile and separate Windows x64 / Linux ARM64 portable preview packages.
- Linux installed compilation/upgrade and real browser verified; 254 Rust, 99 source, 141 dist, 9 install profiles. Windows PE / ARM QEMU portable previews, physical platform certification separate.

## 0.1.0-alpha.77 (development candidate)
- Cached embedded UI host/origin and borrowed static responses preserve exact admission and response boundaries without copying asset bytes.
- Compact fullstack developer option and reproducible load/stability matrix with exact acknowledged state, latencies, CPU/RSS/disk and recovery checks.
- Exact local integrated verification: 258 Rust, 100 source, 141 dist, 10 install profiles; 49,152 matrix and 59,675 sustained requests without errors. GitHub backup after local commit.

## 0.1.0-alpha.78 (development candidate)
- Harden rehashed malformed SQLite snapshot header/schema-page envelope rejection, distinguish verified format from full integrity on open.
- Strict actual streamed member-byte bounds in Windows portable installer preview.
- Real embedded browser adversarial checks and tenant-scoped TLS workspace with private data, grants and durable recovery.
- Internal security review and exact regression verified: 258 Rust, 102 source, 141 dist, 10 install profiles. Not independent external audit or public production claim.

## 0.1.0-alpha.79 (frozen candidate)
- Exact native frozen binary, fixture and config digests, unique run ID and fixed representative workload with controlled restart, continuity, resource and exact data checks.
- Namespace-aware independent monitor and real rehearsal proving live advancing heartbeat; rehearsal cannot be official pass.
- Exact candidate verification: 258 Rust, 104 source, 141 dist, 10 profiles. Official 72h pending. Official 72h starts only after candidate frozen and confirmed live.
