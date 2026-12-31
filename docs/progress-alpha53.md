# Progress log — 0.1.0-alpha.53
Date: 2026-12-29 WIB. Alpha.1–52 remain separate checkpoints.

## Implemented
- Opt-in GET_HYDRATE static plaintext loopback route, synchronous
  fn(Int)->Text, strict exact page JSON title/heading/paragraphs/
  signed64 counter. Separate manifest network_hydrate and operator
  TERN_ALLOW_HYDRATE=loopback. Compiler rejects auth/TLS/dynamic port,
  duplicate routes and wrong handler signature; native runtime checks
  explicit operator grant and route-table mode. Ordinary GET_PAGE/SSG
  retain existing strict script-free CSP.
- Shared escaped page renderer emits fixed IDs/anchor and exact counter
  with disabled button, fixed same-origin /app.mjs (no raw HTML or
  script URL). Distinct fixed hydration CSP with script-src self
  wasm-unsafe-eval, hashed CSS, connect self; no inline script or form
  action. Dev validates hydration metadata, response media/status and
  exact policy, uses known private assets. JSON clients refuse HTML;
  dev bearer/TLS refusal unchanged. Empty frontend API grants permitted
  only for actual HTML-only hydration contract + DOM permission (initial
  test exposed old dev policy requiring JSON grant; narrowed exception
  and tested legacy/mixed/no-UI denial).
- Native first paint visible with JavaScript off, compiled Wasm reads
  existing exact i64, adds reactive event without duplicate DOM; on
  pagehide disposer removes callbacks, persisted pageshow remounts.
  Counter state is presentation, never authoritative backend input.
- Actual 222 native/compile/dev/browser integration checks passed,
  33 separate JS media/CSP/reflection checks. Strict malformed JSON,
  wrong/float/out-of-range counter, duplicate and oversized data,
  literal HTML injection, exact signed64 endpoints, navigation/browser
  Back and simulated persisted page restore, inline script blocked,
  no external asset URLs, legacy SSR no JS, auth and missing permission
  denial. Actual Chrome headless-shell sandbox enabled.
- Local source example examples/hydrated with one-command dev.
  No general declarative SSR/router, public deployment, bearer/TLS
  hydration, or production authorization claim.

## Next / stable gates
User prioritizes quick 1.0. Continue .54 reusable structured async,
.55 user auth, further optimization/security/registry/portability/CI.
See docs/release-gates.md and docs/release-soak-plan.md; version numbers
not mandatory, wait for real evidence (including 72h fixed-candidate
representative soak and independent security audit).

## Verified distribution and storage
- 170 Rust workspace tests, fmt/Clippy warnings denied, locked offline
  release, full prior source regression. Hydration222 + JS media33
  each source/dist, components65/host93, nested46, PG97/Maria191/
  Mongo195/Firestore228/cloud111/API74/cleanup41/Chrome25, controlled
  local TLS63/45, SBOM92, VSIX and dist checksums verified.
- Compiler 2,501,104 B (+8,192). Three prior mixed-route binaries
  (hybrid/Todo/Firestore API) each +4,096 B; every other measured
  prior artifact unchanged byte size. New native hydrated server
  1,886,728 B; hydration Wasm 543 B. Five frontend assets 48,158 B
  raw / estimated gzip 14,702 B, excluding dynamic HTML and transfer
  headers. Shared host unchanged.
- Core Linux profile 1,532,064 B, dedicated hydration developer ZIP
  6,263,442 B (includes compiler, full runtime archive, example and
  licenses, no unrelated optional driver archive); prebuilt native
  and Wasm builds verified without Rust/Cargo PATH, explicit operator
  grant refusal verified. Other isolated profiles pass. System LLVM,
  linker, Node and data remain separate.
 
## Prior checkpoint (alpha.52)
# Progress log — 0.1.0-alpha.52
Date: 2026-12-29 WIB. Alpha.1–51 remain separate checkpoints.

## Implemented
- TernUI contextual events: `ui.on_click_int(element,context,handler)`
  requires synchronous local fn(Int)->Unit, explicit UI permission,
  compiler/effects/module identity checks, separate bounded typed Wasm
  dispatcher table/count export. Host validates exact import arity,
  signed64 BigInt context and handler index; old zero-arg callbacks
  unchanged. Context captured at registration, not from DOM metadata.
- Reusable module component constructor and a shared typed handler
  render independently reactive counters. Demo 1,477 B Wasm.
- `ui.remove(id)`: only instance-generated subtree; preflight validates
  every element descendant before altering DOM, denies caller-owned root
  and foreign children; removes affected listener/binding registrations,
  reclaims capacity, old callback closures inactive. Signal keys remain
  explicit per-instance application state and are reused on remount.
  Reparented-outside-root nodes cannot trigger callbacks. Initial run
  failure disposes generated resources; no transactional rollback on
  caller-owned DOM. No general hostile-Wasm isolation claim.
- Actual 65 compiler and Chrome integration checks, 93 independent
  simulated-DOM/forged ABI and lifecycle assertions, two shared-handler
  counters with distinct state, signed64 extremes, injected DOM data
  not affecting context, 300 remove/remount cycles, foreign child denied,
  detached callback inert and disposal retains original DOM. Actual
  browser Chrome headless-shell 159, sandbox enabled. Prior static class
  host90/compile41 and zero-argument callbacks verified.
- Soak release gate prepared in parallel: `benchmarks/soak_todo.py`
  implements synthetic, loopback, hash-identified candidate run, mixed
  CRUD/four concurrent reads, periodic graceful process restarts and
  durable readback; 30.161 sec rehearsal, 262 requests, 0 errors,
  27 cycles, 3 successful restarts, peak native server RSS8,302,592 B
  and store12,328 B. NOT the required final 72h candidate soak.

## Next / stable gates
Alpha.53 typed routing/SSR/hydration, .54 async/concurrency, .55 user
auth, .56 optimization, .57 registry, .58 cross-platform, .59 security
and load, .60 evaluate Beta. These numbers are conditional, not a release
requirement. Earliest eligible fixed release candidate should undergo real
representative 72h soak while documentation/target CI/security review
progress. No production certification without evidence.

## Verified distribution and storage
- 170 Rust workspace tests, rustfmt/Clippy warnings denied, locked
  release build and full prior source regression. Component65/host93
  repeated on distribution, class41/host90, actual Chrome hybrid25,
  PG97/Maria191/Mongo195/Firestore228/cloud111/API74/direct46/cleanup41,
  controlled TLS63/45 requests, SBOM92 and dist checksums/VSIX.
- Compiler 2,492,912 B (+12,288); all prior measured noncompiler
  binaries unchanged size. Shared JS host increased 3,383 B raw and
  hybrid per-asset gzip estimate +931 B. Component demo 1,477 B Wasm,
  five static assets 49,476 B raw / estimated gzip 15,282 B.
- Core Linux ZIP 1,531,929 B, isolated no Rust/Cargo PATH tests passed;
  Firestore-web 4,968,345 B, Firestore 3,108,698 B, MongoDB 3,076,255 B.
  Portable components demo ZIP 22,412 B includes complete sources,
  assets and license, SHA256 manifest; extracted-only Chrome local
  run verified independent clicks and state-preserving remount.
  Installed system LLVM/linker/libcurl/emulator not included.

## Prior checkpoint (alpha.51)
# Progress log — 0.1.0-alpha.51
Date: 2026-12-29 WIB. Alpha.1–50 remain separate checkpoints.

## Implemented
- Direct copyable nested Array/Option/Result types and inference (e.g.
  `Option<Array<Int,3>>`, `Result<Option<Int>,Int>`,
  `Array<Array<Int,2>,2>`), no wrapper record in common cases.
  Canonical 63-bit compact prefix subtree with 3-bit tags, 10-bit
  nominal record IDs, 11-bit array lengths and sentinel. No heap
  allocation/global intern or pointer-backed types; ValueItem still
  16 B on 64-bit. Canonical equality and module record remap verified;
  total 1024 nominal records checked before merge. Packed tree limit
  independent of annotation/inference depth and layout word/node limit.
- Separate copyable aggregate mask in semantic unification, preserving
  rejection of Text/List/Owned/loans/Response in by-value containers.
  Inferred ancestor/descendant merge rejected via iterative bounded
  occurs-check, depth guard before type parsing/unification/resolution;
  previous recursive nominal record layout denial retained.
- Existing native/Wasm LLVM aggregate and copied typed JSON paths
  extended by recursive shape decode. Native/Wasm distinguishes
  Some(None) from None, but direct Option<Option<T>> contracts refused
  explicitly because untagged JSON null would lose this distinction.
  Native HTTP and frontend use same supported layout/schema; no
  changes to JSON ABI nor user-facing security grants.
- Actual source integration 46 checks passed: native and Wasm debug/
  release/size, inferred and annotated containers, copy and nested
  match, zero-length arrays, distinct nominal identities and deterministic
  output, type mismatch/recursion/heap escape/size denial, typed HTTP
  signed64 limits and malformed body, two actual compiled Wasm POSTs
  and forged word-count refusal. Unit packed roundtrip, equality,
  remap to record1023, 63-bit boundary and 16B ValueItem passed.

## Next / stable gates
Alpha.52 reusable UI and scoped reactive components (see next design).
Generalized heap aggregate/lifetime/MIR still incomplete. Continue .53
routing/SSR/hydration, .54 async, .55 user auth, .56 resource optimization,
.57 registry/signing, .58 portability, .59 load/security, .60 evaluate Beta.
Independent audit, remote CI, real cloud authorization and 72-hour
representative soak remain required. No production certification.

## Verified distribution and storage
- 170 Rust workspace tests, locked offline build, rustfmt/Clippy
  warnings denied. Comprehensive source suite initially found malformed
  `Array<Owned,2>` diagnostic regression: rejected, but parser emitted
  expected "<" instead of prior semantic diagnostic. Added early
  copyable-payload guard, re-ran Rust tests, nested56/direct46,
  nested wire22, List102/typed List67 and completed all remaining
  source checks. Final distribution re-ran selected integration/driver
  tests: direct46, authenticated Firestore API74, PG97/Maria191/
  Mongo195/Firestore228/cloud111, cleanup41, Chrome25, all checksums.
  Controlled TLS63/45 and SBOM92, VSIX verified.
- Compiler 2,480,624 B (+12,288); all 21 prior measured noncompiler
  artifacts unchanged byte size. Nested type example native 14,376 B,
  Wasm 292 B; these are optimized example sizes, not general app limits.
- Core developer Linux ZIP 1,524,523 B; includes native/Wasm nested
  sample and Tailwind demo; Firestore-web profile 4,961,681 B,
  standalone Firestore 3,102,252 B, MongoDB 3,069,834 B. All
  isolated prebuilt profile tests without Rust/Cargo PATH passed.
  System LLVM/C compiler/Wasm linker, data, and installed DB
  dependencies separate.
 
## Prior checkpoint (alpha.50)
# Progress log — 0.1.0-alpha.50
Date: 2026-12-29 WIB. Alpha.1–49 remain separate checkpoints.

## Implemented
- Firestore local demo emulator with actual authenticated native TernWeb.
  New `db.firestore_try_get_int(collection,key)->Result<Int,Int>`.
  Missing -> Err(1); malformed/error/timeout -> Err(2); success -> Ok(value).
  Compiler emits status + initialized output pointer ABI into native Result;
  strict literal ASCII names, exact Int64, no leaked DB messages.
- Mixed program requires new explicit `database_firestore_emulator_http_read`
  manifest grant and existing project/bearer/listen grants. Every listener
  authenticated loopback typed route; transitive fail-stop operation/open,
  recursive listen and mixed writes denied in callbacks/program. Cloud and
  other drivers still rejected from this mixed runtime. Existing browser
  operator-bearer restrictions preserved.
- Initial multi-staticlib linker experiment failed due to duplicate Rust
  personality, panic and argv-init symbols; fixed with one dedicated
  `libtern_firestore_web.a` combined link unit (same sources, one std,
  no suppression of duplicate-symbol errors). Standalone profiles stay
  separate. Server binary 1,907,208 B with TLS-capable HTTP, lazy libcurl;
  emulator, system libraries and app data are separate dependencies.
- Actual real pinned emulator and native API source: 74 checks passed,
  27 requests observed through synthetic loopback relay. Wrong/no bearer
  causes zero DB requests; exact Int64 bounds, missing/invalid, 3.01s
  deadline and later successful read, 20 concurrent accepted requests
  across 4 transport workers; generated callbacks still serial.
- No real Google project or IAM credentials contacted. No browser gateway
  or public user auth added. Existing SQLite fullstack remains verified
  from prior checkpoints; secure Firestore UI gateway/writes are pending.

## Next / stable gates
Alpha.51 generalized type/layout/memory/MIR. Roadmap subject to tests:
.52 reusable UI; .53 routing/SSR/hydration; .54 async/concurrency;
.55 app auth; .56 optimization; .57 registry/signing; .58 Windows/macOS/ARM;
.59 load/security; .60 evaluate Beta. Remote CI, broader DB operations,
independent security audit and representative 72-hour soak remain.

## Verified distribution and storage
- Full prior source regression, 169 Rust tests, Clippy warnings denied,
  actual controlled cloud TLS 63/45 requests, target Firestore API 74
  source and 74 actual distribution checks; PG97/Maria191/Mongo195/
  Firestore228/cloud111, temp cleanup41, real Chrome hybrid25, all
  checksums, SBOM92, and VSIX verified.
- Compiler 2,468,336 B (+4,096); all 20 other measured prior artifacts
  unchanged byte size. New API 1,907,208 B. Combined optional runtime
  profile 17,305,228 B compiler+archive before licenses and compression.
  Selective Firestore-web ZIP 4,957,375 B; Firestore standalone
  3,097,688 B; MongoDB 3,065,427 B. Isolated native/Wasm app build
  using prebuilt profile without Rust/Cargo PATH passed.
- The API read returns HTTP 200 with typed application Result/error;
  bearer protects loopback only, not production end-user auth. No new
  Firestore UI gateway, live cloud or writes in callbacks.
 
## Prior checkpoint (alpha.49)
# Progress log — 0.1.0-alpha.49
Date: 2026-12-29 WIB. Alpha.1–48 remain separate checkpoints.

## Implemented
- MongoDB and Firestore (emulator and cloud transport): actual
  typed Int64 and Bool read/new insert/conditional update/delete. New
  `*_get_bool` returns compiler Bool (true/false), not Int alias;
  input Bool is checked by compiler and native ABI conversion.
  Typed read rejects wrong type; exists recognizes both exact schemas.
- MongoDB native atomic BSON compare filter: literal ID, simple binary
  collation, exact BSON long/bool type and expected value, two-field
  shape with objectToArray count. Update one with upsert=false; delete
  one; strict acknowledged matched/modified/deleted count. No raw BSON
  expression from user, no overwrite on insert, no arbitrary selector,
  separate delete manifest/operator scope plus write and server role.
  Actual reader denied update, restricted mutator without server remove
  denied deletion; false match no mutation, malformed docs no accidental
  write, case-insensitive collection cannot change wrong-case key.
  Value CAS may match if old value was changed away and restored (ABA).
  195 actual target tests on MongoDB 7.0.50 + C driver 1.30.4.
- Firestore strict GET + one-write official Commit with exact
  updateTime prior-version precondition and updateMask value, or delete
  with matching updateTime. Pinned emulator 1.19.8 incorrectly parsed
  PATCH query-string timestamp as base version zero in direct synthetic
  experiment; Commit JSON correctly applies and rejects stale
  version. Never weakened to exists-only/no precondition. Response
  writeResults exactly one result, commitTime valid UTC, update
  updateTime valid, delete empty result. Combined GET+Commit 3s budget,
  missing/mismatched/stale returns 0, malformed/other failures fail-stop,
  no ambiguous write retry. Real emulator race relay changes record
  between connector GET and write: both update and delete rejected,
  newer values preserved. 228 actual emulator target checks passed.
- Separate cloud mode wire same conditional Commit, no live Google
  calls or credentials. 63 actual controlled local HTTPS checks, 45
  observed synthetic requests, both TLS versions, cert/host/auth,
  exact write mask/precondition, stale and malformed ack denial, overall
  3s operation budget including 1.7s GET + 1.7s Commit.
  111 source native cloud compile/config checks including Bool/update/
  delete grant and endpoint (authorized app builds, never executes live).
- Compiler, runtime and language examples updated. Source targeted tests
  successful; previous regression, distribution and exact size measurements
  separately recorded.
- Actual Google production authorization still outstanding pending
  authorized test project, never claimed verified.

## Next / stable gates
Alpha.50: secure full-stack document DB integration, start with local
emulator authenticated TernWeb and nonfatal bounded DB Results; do not
enable existing fail-stop driver indiscriminately in HTTP callbacks.
See docs/fullstack-db-design-alpha50.md. Then .51 types/heap/MIR;
.52 UI; .53 router/SSR/hydration; .54 concurrency; .55 app auth;
.56 resources; .57 remote registry/signing; .58 Windows/macOS/ARM;
.59 load/security; .60 evaluate Beta. Actual tests determine roadmap.
Remote CI, broad DB operations/types, independent security review and
representative 72-hour soak still outstanding.

## Verified distribution and storage
- Full prior regression passed. Source and dist MongoDB195, Firestore
  emulator228, Firestore cloud native config111; actual cloud TLS
  controlled fixture63 with 45 requests; PG97/Maria191/Redis119,
  private cleanup41, actual Chrome mixed frontend25; 169 Rust workspace
  tests and separate TLS fixture, Clippy warnings denied, SBOM91
  components, packaged VSIX and dist checksums verified.
- Compiler 2,464,240 B (+4,096). MongoDB mutation native app 432,616 B;
  Firestore emulator mutation 481,776 B, cloud mutation 485,872 B.
  Mongo read unchanged 408,040 B, Mongo insert +4,096 B, Firestore
  existing read/cloud read 473,584 B (+45,056 due to shared scalar/JSON
  code). All non-Mongo/Firestore reference apps unchanged. Optional
  Mongo/Firestore developer archives 7,106,384 and 7,096,262 B; shared
  DB client system software separate. No clean-install/production
  caching claim.
- Selective MongoDB profile 3,063,926 B ZIP (10,579,809 B expanded),
  Firestore profile 3,095,894 B ZIP (10,569,693 B expanded), 180 files
  each; isolated native/Wasm including mutation build without Rust/Cargo
  PATH, optional runtime isolation verified.
