# Roadmap to 1.0.0
1. Language foundation: lexer, parser, diagnostics, core scalar types and functions.
2. Native LLVM: type inference, LLVM IR, object/link, CLI and real executable tests.
3. Safety: ownership/borrow/lifetime analysis, collections, effects, permissions.
4. Concurrency: async, cancellation, bounded queues, I/O.
5. Backend: mature HTTP/TLS, JSON, TernDB.
6. Frontend: Wasm, TernUI, events/reactivity.
7. Full-stack typed contracts, SSR/hydration, unified dev.
8. Package manager, formatter, LSP, AI tooling.
9. Hardening: fuzzing, load/72-hour soak, independent security review, target CI.
10. Stable 1.0 only after release checklist. Do not equate alpha milestone with production readiness.

Alpha.3 progress: initial affine stack-cell borrow checking, scalar tagged sums, transitive effects and strict manifest grants; one typed HTTP route handler; language test runner and Cargo SBOM. Full standalone IR, heap ownership, general generics/lifetimes, async scheduler/TLS, real browser framework and production audit remain open.

Alpha.4: native cooperative timer/channel tasks, cancellation, typed numeric-path HTTP JSON API, initial reactive Wasm component host. Full async futures, nonblocking networking, generalized route/request/response, complete schema/serialization, browser verification and performance/audit gates remain.

Alpha.5: initial local dependency manager/archives/lock, token-preserving formatter and conservative lint, real stdio LSP plus local VSIX. Remote registry, transitive solver, real VS Code host verification, signing, owned heap strings and standalone compiler IR remain open.

Alpha.6: bounded native heap-owned UTF-8 Text with affine lexical loans and resource cleanup. Consuming synchronous Text parameters and returns; nested heap aggregates, standalone typed MIR and Wasm heap support remain open.

Alpha.7: typed GET and POST scalar-record contracts, JSON Schema export, typed backend serializer and checked browser/Node client, bounded local HTTP transport. Dynamic/owned request strings, generic nested schemas, route groups/middleware/TLS/auth, nonblocking networking, persistent DB, native Wasm frontend fetch integration and actual browser/production audit remain.

Alpha.8: durable bounded private-directory SQLite snapshots with named grants, transactional checksummed migrations, typed POST counter survives restart. General transactions, remote PostgreSQL, encryption, multiwriter, richer records/request strings and Wasm browser fetch/forms remain open.

Alpha.9: integrated typed scalar-record Wasm frontend API and controlled inputs, reference counter through local proxy/native backend/TernDB across restart. Browser GUI certification, richer payloads/forms/router, SSR/hydration, general async/TLS/auth, package registry/signing, cross-platform and whole-program compiler remain open.

Alpha.10: bounded nested nominal value layouts, Array/Option/Result of records, chained mutation, cross-module nominal signatures and recursive JSON output. General recursive generic type interning, nested request/Wasm client ABI, heap collections and imports of type names remain open.

Alpha.11: recursive copyable numeric JSON request/response client ABI with tag words and strict recursive decode; real nested POST and Wasm callbacks. Owned network strings, general heap aggregates, richer networking/transactions and production release gates still open.

Alpha.12: native bounded Unicode Text operations and dedicated owned GET/POST JSON Text routes. Compiler transfers ownership across the generated adapter and cleans up on serialization failure. General Wasm Text/affine aggregates and production release gates remain.

Alpha.13: prepared owned Text parameters and strict unique owned Text results, real native HTTP text write/read through durable TernDB. General transactions, absence/error sums for owned payloads, Wasm Text and all stable-release gates remain.

Alpha.14: per-instance Wasm Text arena using same checked affine compiler and synchronous cleanup, Unicode native/Wasm differential tests, scoped UI text input and literal display. Dedicated typed Text frontend API transport, general heap aggregates, SSR/hydration, production networking and release gates remain.

Alpha.15: dedicated Text GET/POST frontend transport, exact schema and per-site unique response ownership, actual compiled Wasm form -> same-origin proxy -> native HTTP Text -> durable SQLite -> GET on restart. Ordinary recursive numeric ABI preserved. General affine aggregates, production routing/middleware/auth, transactions, runtime concurrency/SSR/browser and release gates remain.

Alpha.16: bounded static mixed numeric/Text GET/POST route table on one native listener with exact method/prefix dispatch, real persistent notes save/load without changing servers and restart verification. Production authentication/TLS/general async and transaction, heap aggregate and release gates remain.

Alpha.17: restricted callback-based atomic persistent transactions with typed Int arguments, commit/rollback, single snapshot, no nested store/admin/network/task/recursive/loop effects. Tested real persisted transfer including Unicode audit, unchanged hash on rollback/fatal failure and HTTP route. General transaction errors/loops, remote/multiwriter DB, public auth/TLS and release gates remain.

Alpha.18: explicit bearer-protected static native route table, private operator secret file with no-follow ownership checks, fixed-length constant-time comparison, auth before body dispatch, browser-contract denial, optional safe request metrics. Production TLS, multiuser auth/access policies, rate limiting, true async and all release gates remain.

Alpha.19: explicit native TLS1.2/1.3 via maintained Rustls/ring, TLS + optional bearer, private PEM operator files, no plaintext downgrade, absolute handshake/socket deadlines, TLS contract origin grants. Local HTTPS only; HTTP2/WS, public auth/ACME/production networking, concurrency and stable release gates remain.

Alpha.20: bounded opt-in 1..8 parallel TCP/TLS connection transport, one socket per slot, serial main-thread application dispatch preserving affine Text and SQLite, accepted cap/drain/join and safe logs. General application concurrency, CPU budget, rate limits, advanced frontend and stable release gates remain.

Alpha.21: native dynamic List<Int> with real Vec allocation, distinct ownership, immutable/exclusive loans, clone/consume/return, bounded capacity and independent typed ABI, randomized operations and stale/cross-kind tests. Wasm parity, more element types/collections, generic ownership and production gates remain.

Alpha.22: dynamic List<Int> native/Wasm parity with bounded exact i64 per-instance JS backing, independent typed-import checks and disposal of both heap registries. List UI event demo and real Wasm host differential; generic collection element types, Map/Set, advanced UI and release gates remain.

Alpha.23: concise List<Int> initialization, builtin len and index syntax, exclusive mutable index assignment, safe Option<Int> lookup/pop on native/Wasm. General generic collections, frontend/platform verification and production release gates remain.

Alpha.24: strongly typed List<Int>, List<Float>, List<Bool>, distinct kind tag and raw scalar word ABI across native/Wasm, shared capacity and strict cross-kind rejection. General generics, String/aggregate lists, Map/Set, broader UI and production gates remain.

Alpha.25: one-command local full-stack dev build/serve/stop, private asset snapshot and generated contract consistency, strict bounded same-origin loopback proxy plus owned backend supervision. Production deployment, genuine browser/native platform tests, live reload, SSR and remaining release gates still pending.

Alpha.26: optional global native listener admission (429, monotonic shared burst/refill) and deterministic handler work budget with generated native charges and fatal exhaustion; per-user/distributed quotas, actual CPU isolation, public networking, independent review and remaining gates open.

Alpha.27: native-only bounded file input, exact static/operational grants, owned UTF-8, transitive restrictions, real file-processing example and LSP. General filesystem writes, CLI arguments/stdin, JSON library, other standard-library modules and full release gates remain.

Alpha.28: native bounded process args/stdin, exact grants, run -- raw forwarding, actual CLI examples, typed resource IR and transitive restrictions. JSON, filesystem writes, broader library types and remaining production gates pending.

Alpha.29: bounded native std.json strict shared parser/query/quote, typed scalar results and actual JSON parser example. General Json type, typed aggregate serialization and native/Wasm parity remain pending with broader gates.

Alpha.30: std.json native/WebAssembly query parity, exact Int across JS, float roundtrip, independent bounded host parser, actual JSON viewer and forged ABI regression. Generic Json DOM and aggregate serialization, broader stdlib/main release gates remain.

Alpha.31: actual required full-stack Todo CRUD + dashboard example with persistent eight-slot model, mixed typed routes, native/Wasm TernScript logic, direct HTTP/native DB and actual Chrome restart verification. Remaining requested framework and deployment capabilities, full type system and stable release gates remain.

Alpha.32: safe init, local package aliases and explicit local update, typed doc, bounded offline local integrity audit, real pure-native benchmark, dedicated bounded 32-client benchmark server. Managed-output clean pending; full compiler/runtime/platform/production and independent security gate remain.

Alpha.33: managed native/Wasm build lifecycle and indexed dry-run/clean, refusing unknown, modified or linked files. Remaining master scope and release gates unchanged.

Alpha.34: event-woken parallel HTTP dispatcher, measured repeated local before/after with unchanged serial control. Graceful operator-triggered shutdown and broader production/network concurrency remain open.

Alpha.35: opt-in operator graceful HTTP stop/drain with scoped Linux signals, unchanged absolute transport budgets. No forced callback preemption or guarantee against unrelated native signal changes; remaining production gates stay open.

Alpha.36: developer-ready local full-stack scaffold with exact compiler-generated contracts, source/native/Wasm/SQLite workflow, explicit operator grants and no-overwrite. SSR/SSG/hydration/routing and broader release gates remain open.

Alpha.37: actual restricted SSG of text-only multi-page static HTML and CSS from compiled native renderer, escaped data and explicit output lifecycle. Dynamic SSR/hydration/router and broader feature/release gates stay open.

Alpha.38: restricted dynamic native SSR via GET_PAGE, shared escaped renderer with SSG, explicit HTML media contract and fixed hashed CSS. General component/hydration/client navigation/routing and broad production gates remain open.

Alpha.39: concise Text/Int/Bool formatting and safe optional canonical parsing, ASCII trim, beginner examples verified native/Wasm. General string/collection types and standard-library breadth remain open.

Alpha.40: unified local hybrid SSR/Wasm/typed JSON development with separate fixed content policies and real durable shared-store browser flow. Hydration/general UI/router and production deployment remain separate.

The TernDB goal includes a modular driver architecture: SQLite existing,
then PostgreSQL, MySQL/MariaDB, document databases (MongoDB/Firestore),
and key-value drivers (Redis). Distinct database capabilities must be
explicit rather than pretending all SQL and NoSQL systems share identical
semantics. Add only individually implemented and verified drivers,
preserving explicit operator grants, bounded operations, secrets and safe
parameterization. Broad extensibility is the goal, not a claim that every
existing database is supported.

Storage is a first-class budget across installed developer tooling (include
shared toolchain/linker, not just compiler executable), source/build cache,
frontend assets and transfer (raw, compressed, cold and repeat cache),
and deploy closure (native binary plus actual shared libraries/config,
excluding database contents and logs). Measure the same small and larger
reference projects per release, watch for unused drivers inflating
SQLite-only executables, use modular optional dependencies, and improve
compressed deployment and caching separately. Alpha.41 adds repeatable
artifact/asset-size measurement; clean install and production compressed/cached transfer budgets
still need verification. Large project size cannot be guaranteed independent
of code, data, and assets.

Alpha.42 introduces actual Redis standalone TLS integer key-value operations.
Next extend PostgreSQL prepared commands and application-safe transaction
policy, then MySQL/MariaDB and further NoSQL/document connectors
(MongoDB, Firestore and Firebase Realtime Database). Do not silently
normalize SQL and NoSQL semantics or require every driver in each app.
Keep selective profile exports, grow measured reference fixtures and
reduce shared dependency duplication. Developer/source/toolchain and
deployment storage are distinct; per-project artifacts must be measured.
Developer ergonomics: preserve short typed key/value and prepared SQL
operations; converge connection setup on a consistent profile-oriented
interface only when driver selection and grants remain unambiguous at
compile time. Do not emulate document databases by accepting raw SQL,
or collapse missing values into 0; prefer typed Option/Result after
generalized error and resource semantics are tested.

Alpha.43 focuses on TernUI Tailwind compatibility with an explicit
bounded literal class list and real compiled static stylesheet.
Future: concise reusable declarative components, many-page routing,
accessible forms and layout, generalized typed data, further SQL commands
and database-specific connectors. Do not ship a large Tailwind compiler
or npm dependency tree as part of each application.
