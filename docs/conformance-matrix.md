# TernScript master-spec progress (alpha.58)
This is an evidence-based snapshot, not a percentage estimate. The requested
1.0 release is not certified. Earlier implementations remain useful subsets;
a feature marked partial does not imply the complete master requirement.

| Master area | Verified subset | Outstanding |
|---|---|---|
| Language foundation | Lexer/parser, typed scalar inference, functions/control/arrays/records, Option/Result and exhaustive match, direct bounded nested copyable containers, local modules, diagnostics | All numeric widths, Char/Bytes/Str, enums, trait/generic/closure/tuple support, complete language conformance |
| Native compiler | LLVM19 native Linux x86-64 executable, checked arithmetic, size/release/debug, Wasm target | Full ownership-aware MIR, optimizer and platform CI; Windows/macOS/ARM |
| Safety / memory | Stack Owned scalar, affine Text native/Wasm including scalar conversion & safe Option parsing, bounded dynamic native/Wasm List<Int|Float|Bool> with concise indexing and Option lookup, lexical loans, checked indexing and resource drop | General heap aggregates and collections, lifetimes/shared ownership/arenas, full safety audit |
| Runtime / concurrency | Optional linked modules, bounded cooperative timer/channel tasks with independent exact Int context, bounded 1..8 HTTP transport workers with event-driven active dispatcher and optional scoped SIGINT/SIGTERM drain, bounded native file/process input and strict native/Wasm JSON queries | General async/await IO, work-stealing, connection pooling, cancellation and synchronization across general app tasks |
| Backend | Strict typed HTTP JSON, static mixed routes, optional TLS 1.2/1.3 and bearer, scoped TLS principals and per-user quotas, bounded transport, safe metadata logs, optional global admission and fail-closed handler fuel | Public production network architecture, HTTP2/WebSocket, middleware, per-user auth/authorization/rate limits, application CPU isolation |
| Database | SQLite memory and durable private bounded snapshots, prepared params, migrations, restricted atomic callback transactions | Full transaction/error semantics, remote DB, multiwriter and production data management |
| Frontend | Actual compiled Wasm scalar/record/Text/List<Int> logic, DOM root grants, contextual reusable components/remove/remount, events/signals/forms, typed API bridge tested through real native API, simulated DOM, and headless Chrome JSON/notes, restricted static multi-page HTML/CSS generation and escaped native dynamic GET_PAGE SSR | Multi-browser/mobile/interactive GUI coverage, rich components, general SSR/hydration, advanced CSS/router |
| Full-stack | Reference counter/notes, nested contract and Todo CRUD/dashboard, actual native HTTP+SQLite with Wasm UI host and persistent notes/Todo in real headless Chrome; strict copied typed API transport, server-local List/Option lookup, explicit one-command loopback dev with separate native SSR HTML navigation plus Wasm/JSON API | General application framework, production gateway/host deployment, all requested example apps |
| Developer tools | CLI init/new (basic/fullstack template)/run/build/managed build/clean/ssg/check/context/ast/symbols/ir/contracts/dev/fmt/lint/test/doc/audit/bench, deterministic local package add/remove/update and integrity lock, LSP, VSIX | Complete standard library, remote/transitive resolver, live-reload workflows, GUI IDE certification |
| Release | Locked offline vendor, Rustfmt/Clippy, unit/regression and local microbench, unsigned SBOM/dist checksums and safe ZIP restore | Signed artifacts, real remote CI on production targets, external audit with no critical/high issues, representative 72h soak, production deployment docs |

The earlier native/host tests and benchmark logs are preserved under docs and
benchmarks. The local Linux CI configuration is prepared but remote execution
has not been observed. A loopback request benchmark and unit tests do not establish public service reliability. Alpha.30 separately verified actual sandbox-enabled Chrome for Testing 159.0.8154.112 with Playwright1.62.0, real browser DOM JSON viewer 1500 events, and persistent notes same-origin POST/restart/GET through strict dev proxy. Alpha.31 also verified Todo CRUD/dashboard/restart in actual headless Chrome. Only these Chrome cases are verified; broader browser/interactive GUI coverage remains open.

Alpha.41: standalone native PostgreSQL scalar integer queries through actual loopback TLS, independent profile grant, bound Int and strict single-row result; 70 integration checks. No PostgreSQL HTTP integration or all-driver compatibility claim. NoSQL, MySQL/MariaDB, remote drivers, production and cross-platform gates remain open. Size report separates developer tooling, browser assets and native deploy closure.

Alpha.42: actual Redis NoSQL standalone TLS Int SET/GET/EXISTS with literal
namespace manifest/operator grant, ACL, bounded fixed protocol, separate
runtime. 119 real test checks. Additional SQL, document DB, remote hosts,
full-stack driver integration and stable release gates remain pending.

Alpha.43: new literal TernUI class assignment and actual official Tailwind
4.3.5 standalone compile of .tern/HTML sources, minified static CSS;
41 source and 90 forged/scope checks, 29 real Chrome checks and 40
packaged byte/browser tests. Actual responsive, reactive counter.
Separate compact static deployment artifact. MariaDB rootless TLS
feasibility succeeded through CLI; no driver yet. Private temporary
build leak reproduced for next fix. Production gates remain incomplete.

Alpha.44: PostgreSQL prepared Int commands and independent write
permissions, 97 actual TLS/result/transaction checks; optional MariaDB
standalone read-only scalar integer connector with independent CA/IP/leaf
pin verification and least-privileged role (109 checks on MariaDB 11.8.9).
Exact private build temporary cleanup (41 checks). Both connectors remain
limited to native standalone, loopback TLS and explicit grants; MariaDB
prepared binding, remote host support, MySQL compatibility verification and
document databases are still needed. No production certification.

Alpha.45: optional MariaDB native prepared integer query and command
with independent write effect/operator grant, pre/post result shape
validation, real affected-row and commit/rollback test (191 checks).
MongoDB 7.0.50 + C driver 1.30.4 verified local reference feasibility:
TLS/SCRAM, signed64 BSON, restricted roles. No MongoDB TernScript API
or MySQL/Firebase interoperability claimed; production gates remain.

Alpha.46: MongoDB official C/BSON 1.30.4 optional native standalone,
real loopback MongoDB 7.0.50 TLS/SCRAM, strict Int64 BSON read/existence/
new insert, separate write effect/operator/role, absolute watchdog.
137 actual integration checks including wrong TLS host/CA/credentials.
Firestore 1.19.8 local emulator feasibility only, 8 REST checks twice;
no TernScript Firebase connector or production OAuth claim.

Alpha.47: actual local Firestore Emulator 1.19.8, fixed loopback native
libcurl 8.14.1, demo-target and write manifest/operator grants, strict
integerValue/document parsing, new insert (no overwrite), bounded
HTTP/no proxy/redirect or live fallback. 168 actual source tests.
Emulator-only admin bypass; no production OAuth, Security Rules parity
or actual production connector claim. Stable gates remain open.

Alpha.48: explicit Firestore cloud-client fixed HTTPS transport,
token file and ID-token/IAM mode separated from emulator. 46 actual
local TLS fixture checks, 22 observed requests, TLS1.2/1.3, synthetic
tokens only; 101 native config/credential/endpoint checks. Local JWT
metadata checks not signature verification; actual Google service/IAM/
Rules behavior unverified, authorized test project needed.

Alpha.49: actual MongoDB and Firestore Int64/Bool typed scalar CRUD:
conditional update/delete with expected old value, distinct delete
grant and real MongoDB role/collation/type/shape/ack. Firestore single
Commit updateTime precondition (query-string PATCH emulator bug avoided),
explicit updateMask and actual competing-write race denial. Target
Mongo195, Firestore emulator228, cloud native111, cloud TLS local63/45
requests; no actual Google production authorization or arbitrary document
queries. Existing stable gates remain.


Alpha.50: native authenticated loopback Firestore emulator read API with
nonfatal Result<Int,Int>, explicit mixed read grant, all-listener
authentication and transitive fail-stop callback rejection. Single
combined optional static library (no duplicate Rust std initialization,
no other DB). Actual source 74 integration checks, 27 relay-observed
emulator requests, 20 concurrent accepted requests all correct; timeout
3.01s and next read works. Missing, invalid, timeout remain typed errors.
Browser operator-auth protection unchanged; no live remote IAM, frontend
gateway, remote DB pool or mixed writes. Prior SQLite fullstack remains.


Alpha.51: direct bounded nested copyable Array/Option/Result in native
and Wasm. Canonical packed subtree, remapped nominal identities,
inference occurs-check and bounded recursive resolution. Existing
copy-by-value/affine ownership and word/layout limits preserved. 46
actual tests for inference, nested matches and zero arrays, copy semantics,
module identity/deterministic build, type budget denial, real typed
HTTP and two Wasm POSTs; ambiguous direct Option<Option> contracts denied
instead of null conflation. No general heap aggregate/lifetime/MIR claim.


Alpha.52: reusable ordinary module component functions, context-bearing
typed Int click dispatch (exact BigInt), safe generated-subtree removal,
retained explicit instance state/remount, cleanup of binding/listener
registrations and stale callback scope. 65 actual compiler/integration/
Chrome checks and 93 separate simulated-DOM forged ABI/lifecycle assertions;
300 remove/remount cycles in actual Chrome. Old UI classes/zero-arg events
still tested. No general declarative framework/SSR hydration or production
auth claim. Release soak harness prepared and 30s rehearsal passed; mandatory
72-hour fixed-candidate representative soak remains pending.


Alpha.53: explicitly granted static plaintext loopback GET_HYDRATE
strict JSON renderer and fixed UI shell, distinct exact CSP/media
contract; HTML remains visible without JS then compiled Wasm attaches
to existing DOM. Native real strict JSON/limits and 222 permission/
route/renderer/Chrome checks, 33 independent JS media checks, real
navigation/back, pagehide/persisted pageshow, signed64 and inline-script
refusal. Existing GET_PAGE/SSG script-free, HTML not JSON API, dev
auth/TLS refused. Not general router/hydration/public deployment.


Alpha.54: typed reusable native task groups `task.run_int` and
`task.run_for_int`, private async fn(Int)->Unit, exact independent copied
signed64 context retained in frame slot3 across top-level timer/channel
awaits, original zero-arg ABI unchanged. Bounded entry descriptors and
shared scheduler; compiler effect/arity/ownership/runtime limits.
84 new source and 84 distribution checks, old 24 task runtime checks,
172 workspace Rust checks + local controlled TLS fixture, LSP completion.
No general async IO, nested await/loop, concurrent application callbacks,
or certification. Compiler and all previously measured artifacts unchanged
in byte size. New standalone contextual task binary 334216 bytes.


Alpha.55: explicit TLS-only scoped user routes, mandatory root/operator
grants, 1..64 unique random bearer credentials in protected file, exact
named method/prefix scopes, independent per-user quotas, trusted copied
signed64 callback identity and isolation demonstrated through
owner-qualified SQLite example. 196 actual new checks source and dist,
176 workspace Rust plus separately run controlled TLS fixture; existing
legacy auth/transport and typed contracts compatible. No OAuth or dynamic
session/user service, public deployment or automatic DB row policy.
New native users+SQLite/Text/TLS server 3,949,232 bytes. Compiler
2,509,296 bytes (+8,192); measured legacy hybrid/Firestore API +8,192,
Todo and hydrated +12,288; others unchanged.

Alpha.56: opt-in compact runtime, exact deduplicated runtime pool, lossless
transport archives, and measured representative executable/RSS comparisons.
3,298 compact profile integration checks plus DB tests; regular source
regression completed. No language semantics or default runtime changed.
Native Windows without WSL prioritized next, but not verified yet.

Alpha.57: native Windows x64 core compiler cross-build passed, with target-specific CRT diagnostic ABI, Win32 private temporary directory security, exclusive output, explicit LLVM 19.1.7 toolchain and prepared actual native Windows CI. Eight real TernScript programs cross-linked to PE32+ 11,776–12,800 B with ASLR/DEP/high entropy flags verified. Real Windows execution not yet verified, native runtime effects fail closed when not ported. Linux broad source regression, 178 Rust tests and Clippy passed; production gates remain.

Alpha.58: actual user Windows alpha.57 startup/Hello/calculator frontend check passed, no build/run claim. New Windows memory Text/List/JSON runtime cross-linked five examples, five unported effects denied. Static unwind link ensures no toolchain DLL imports in verified examples. Offline Wasm same-frontend scalar evaluator passed 87 Chrome +87 WebKit Linux assertions, no actual iOS/Safari/Android hardware. Linux full source regression completed; distribution post verification in progress.
