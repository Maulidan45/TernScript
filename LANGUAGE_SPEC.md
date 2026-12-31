# TernScript language specification — foundation draft
Normative language subset for milestone 1/2. The complete 1.0 language is subject to the release checklist.
UTF-8 source, case-sensitive Unicode identifiers. Newline or EOF separates statements; braces delimit blocks. No semicolons. Blank lines and // comments are ignored. Newlines are allowed after operators and inside parentheses. 
```ebnf
program = { newline | function | statement } EOF
function = "fn" identifier "(" [ parameter { "," parameter } ] ")" [ "->" type ] ( "=" expression | block )
parameter = identifier [ ":" type ]
type = "Int" | "Float" | "Bool" | "String" | "Unit"
block = "{" { newline | statement } "}"
statement = ("let"|"var"|"const") identifier [":" type] "=" expression
          | identifier ("="|"+="|"-="|"*="|"/=") expression
          | "return" [expression]
          | "if" expression block [ "else" block ]
          | "while" expression block
          | "for" identifier "in" expression ".." expression block
          | expression
expression = unary and binary operators and calls with parenthesized arguments
```
Precedence, low to high: ||, &&, == !=, < <= > >=, + -, * / %, unary ! -, call. Binary operators associate left; evaluation left to right; && and || short-circuit.
Int is signed 64-bit, arithmetic checked (overflow or integer division by zero traps). Float is IEEE binary64. Bool has no implicit numeric conversion. String literals are UTF-8 and NUL-free at this stage, immutable, with static lifetime; scalar variables are values. No implicit numeric conversions. String interpolation supports identifier references in print strings; general interpolation and owned dynamic strings are later milestones. Unit has no value.
let/const immutable, var mutable. Lexical block scope. No shadowing in the initial implementation. Functions have module scope, parameters immutable. All functions must return the declared value on every path; unreachable statements rejected. Function argument and result types can be inferred for the supported constraint subset, ambiguous types rejected. Top-level statements form an implicit entry point; explicit main() may not coexist with executable statements.
Range is half-open and ascending; end evaluated once. No unconstrained unsafe/FFI, filesystem or network language builtins; bounded capabilities are documented below. Native programs are not an OS sandbox.

## Alpha implementation clarifications
- Const initializers are limited to scalar literals and unary operations on such literals. General compile-time constant evaluation is planned.
- Function signatures are monomorphic; no implicit overloading or generics. Inference is constraint based, across all call sites and function bodies. Annotate unresolved types.
- Equality of String values compares contents. Strings are static literals; passing/returning them is safe because storage has static lifetime. Interpolation applies only directly in print("...{name}..."); use doubled braces to print literal braces.
- Int overflow and division/remainder by zero (and MIN / -1, MIN % -1) terminate with TERN-R0001. Linux exits 70; Wasm signals host exception. Float arithmetic follows IEEE 754. Float display formatting differs between native printf and JavaScript host at some values; this is a known cross-target semantic gap.
- Source size in CLI limited to 1 MB; parser nesting 48, each expression operator chain 32. Source diagnostics are first-error only; recovery is not implemented.
- The initial scalar subset does not provide filesystem, network, process, FFI, null, mutable shared references, or heap collections; later supported capabilities are documented below. OS stack exhaustion can occur with excessive recursion; do not execute untrusted programs.

## Alpha.2 fixed-size aggregates and modules
- Array literals infer a homogeneous scalar element type and their exact length. Array<Int,3> is an example explicit annotation. Empty arrays need an annotation. Arrays have zero-based indexing, checked at runtime; negative or >=length index terminates with TERN-R0002. Maximum length 1024. Arrays are value copies, including argument passing and return. Mutable var permits indexed assignment; let does not. for item in array evaluates an array snapshot once, in increasing index order. len returns length.
- Declared struct has up to 128 scalar fields; named constructor fields required exactly once, evaluated left to right. Field access and assignment on var are statically checked. Copy/return is by value. No recursive/nested aggregates, shared heap or references. Private field visibility not yet supported. This is the historical alpha.2 subset; alpha.10 extensions are specified below.
- Module imports resolve from entry directory, using module path segments to locate .tern files. Imports allow alias; only explicitly pub functions callable across module boundary. Module code has no top-level executable statements; cycles rejected. Public functions require scalar/array type annotations. The std.math module provides sqrt, abs, min, max. sqrt(Int) explicitly converts to Float, which can round large integers.
- A Wasm event handler is a no-argument Unit function; std.ui.on_click takes its local name. No function pointer values exposed.
- std.http is native only, std.db native only, std.ui Wasm only. HTTP operator grants TERN_ALLOW_LISTEN exactly the loopback address, database operator grants TERN_ALLOW_DB=memory. UI host grants a DOM root. These are limited capabilities, not a general effect/borrow system. Errors are explicit runtime exits or Wasm exceptions.

## Alpha.3 tagged sum values, ownership and permissions
- Option<T> and Result<T,E> accept scalar parameters only; constructors Some(value), None(), Ok(value), Err(value) are typed and ambiguous payload types require annotation. Tagged aggregate storage is initialized; only a matching branch extracts the active payload. Match is a statement, with exactly one arm per variant, pattern Some(x)/None or Ok(x)/Err(e). Arms may be a braced block or a single statement. Underscore discards the payload. Each arm has a lexical scope; definite return requires all variants to return. No unchecked extraction or implicit null values.
- Owned<T> is an affine stack cell for a scalar T. own(scalar) constructs a cell; move(name) consumes a live owner, transfer or return its scalar-backed storage by value. Plain owner name copy is rejected. read(name) returns a copy of the scalar. write(name,value) requires a mutable owner or exclusive mutable loan. A moved var may be reinitialized by assignment of a new owner. A move on one of several continuing paths makes the owner unavailable on all joined paths; loops must preserve outer owner availability for repeated paths.
- borrow owner as alias {body} creates a read-only lexical loan; borrow mut owner as alias requires mutable var and creates an exclusive loan. While borrowed, owner unavailable (even direct reads); nested loans from the same owner rejected. Alias exists only in block; no copying, moving, returning or passing a loan to another function. LLVM aliases a local stack cell; no heap allocations or general lifetime inference. Affine drop at scope end is stack lifetime, not heap destructor. Native/Wasm share validation.
- assert(Boolean) is a Unit builtin; false traps TERN-R0003 (native exit 73).
- A strict project-local ternscript.toml declares supported effects, default deny. network_listen is exact loopback TCP ports 1024–65535, database_memory and ui_dom are Booleans. Unsupported capabilities must be empty/false. Direct and transitive effects (including handler callbacks) checked conservatively over all declared functions and entry. HTTP calls on undeclared static ports rejected at compile time; dynamic port allowlist checked in compiled program and runtime operator environment. DB/UI require explicit manifest and host/operator grant. Not an OS sandbox.
- std.http.serve_route(port:Int,path:String,handler,max:Int)->Int allows one exact path with named local fn()->String callback. Callback cannot receive borrowed request storage. Response and request count capped; only loopback HTTP/1. This is not async or high-concurrency production routing.

## Alpha.4 structured tasks, typed API and reactive UI
- async fn is a private Unit function taking no arguments or one explicitly annotated Int. await task.sleep(Int), await task.send(channel:Int,value:Int), and let/var name = await task.recv(channel:Int) are valid as direct statements of an async function or its resumable if/else, match and while/range for scopes (extended in alpha.64). Scalar persistent bindings across suspension use a compiler-generated frame; at most 256 locals and 1024 suspension sites. Normal direct calls to async functions are rejected. Await does not block the current step. task.run(f,...) and task.run_for(ms,f,...) start a structured bounded group, await completion in the synchronous caller, and return Int status. For reusable contexts, task.run_int(f,x,...) and task.run_for_int(ms,f,x,...) require 1..64 function/Int pairs; the deadline then contexts evaluate left-to-right exactly once before starting. A fixed descriptor array is allocated at caller entry, accounting for 3 words per task in the checked stack budget. Each task receives an independent signed64 context in frame slot 3 (4..260 total words); old no-argument groups keep the 3..259 word frame and original ABI. Context is immutable, ordinary scalar locals can persist across these suspension sites. Each continuing direct async while or integer range for backedge is an implicit sleep(0) yield, consuming a statically assigned resume state and one runtime step. Range start/end evaluate once left-to-right; hidden index and bound use two of the 256 frame words, and direct range locals must be scalar. In any if/match/while scope containing a suspension, direct lexical bindings and named match payloads must be scalar; non-suspending nested scopes remain ordinary stack storage. Array for-each and all implicit or explicit suspension inside borrowed scopes are denied. No detached tasks; one event-loop thread, at most 64 tasks, 16 group-local channels (0..15), queue capacity 8, FIFO and backpressure. Deadline 1..60000 ms, 65536-step budget; 0 success, 64 invalid operation, 70 step/nesting failure, 75 timeout, 76 deadlock. Timers 0..60000 ms. Deadline is checked between steps, not preemptive. Compiler conservatively excludes blocking capability calls, synchronous helper loops, array for-each in tasks and recursive call chains reachable from async. Transaction callback loop/async restrictions unchanged. Native only; permissions.task_schedule=true required.
- Response is a value type containing status, static text/key, representation kind and Int payload; constructs via http.response, http.json, http.json_int, http.json_object_int. These constructors are pure. serve_api requires a local fn(Int)->Response, route prefix followed by slash and canonical nonnegative decimal Int. Runtime validates status/body, JSON, size and content type, and encodes dynamic key/value with JSON library. Current supported statuses 200..299 except 204/205 and 400..599. All other handler outputs become 500. Root-only manifest grant and exact loopback operator grant unchanged. Native HTTP/1, GET only.
- std.ui.create(parent,tag,id,text) creates allowlisted DOM elements within granted root, no raw HTML or arbitrary URL attributes. state_int(key,initial), read_state(key), set_state(key,value), bind_int(element,key) provide instance-local reactive Int signal semantics. Bounded states, bindings, event listeners, created nodes; dispose removes generated nodes and listeners. Keys/IDs restricted ASCII. Wasm only, explicit manifest permission and granted host root. No real browser verification claim or full declarative component language.

## Alpha.5 ecosystem behavior
- Formatter changes whitespace only, never token sequence/line structure/string or comment spelling; full lexical token equivalence checked and conservative fallback. Explicit write mode only. Lint emits TERN-W0001 (unreachable private function), W0002 (never-mutated var), W0003 (apparently unused import); conservative approximations may miss cases.
- Root manifest [dependencies] entries are direct local package names with {path,version}. Canonical project-relative paths only, no symlinks, exactly numeric X.Y.Z. Package main.tern may expose pub functions and supported std imports, no top-level entry/dependency grants/transitive imports. Root grants package effects. Mandatory deterministic ternscript.lock contains format and package metadata + SHA-256 hashes of manifest and source. Build/check resolve exact verified snapshots; tamper/version mismatch errors TERN-E0404. Local pack/install archives contain just metadata and verified source/manifest strings. No remote registry or download.
- LSP uses bounded stdio JSON-RPC messages, full-sync entry buffers, first compiler error, basic completions, typed hover, document symbols and verified formatting. No running user code on editor open. Unsaved imported modules remain disk snapshots.

### Heap-owned UTF-8 Text (native alpha.6; Wasm alpha.14)
`String` remains a static immutable string; `Text` owns dynamic UTF-8 storage.
```tern
use std.text
var message:Text = text.new("Halo")
borrow mut message as ref {
    text.append(ref," dunia 🌊")
}
let snapshot = text.clone(message)
let transferred = move(message)
text.print(snapshot)
assert(text.equals(transferred,"Halo dunia 🌊"))
```
- `text.new(String) -> Text`, `text.clone(named Text/loan) -> Text`: new independent owner.
- `text.append(named mutable Text/loan, String) -> Unit`, `text.equals(named Text/loan, String) -> Bool`, `text.print(named Text/loan) -> Unit`.
- `text.bytes(named Text/loan) -> Int` counts UTF-8 bytes; `text.chars(named Text/loan) -> Int` counts Unicode scalar values, not grapheme clusters.
- Alpha.12: `text.contains(owner, String)->Bool`, `text.find(owner, String)->Int` (first Unicode scalar index, -1 when absent, empty needle 0); `text.slice(owner, start:Int, end:Int)->Text` is half-open Unicode scalar indexing, invalid bounds trap TERN-R0501. Not grapheme indexing. `text.concat(owner,owner)->Text`, `text.append_text(mutable owner,owner)->Unit` (self-append allowed), `text.replace(owner,needle:String,replacement:String)->Text` (non-overlapping literal matches, empty needle inserts at each scalar boundary). New owners independent; all operands named live owners/loans; caps checked before allocating. Later arguments cannot consume an earlier referenced owner.
- `text.live() -> Int` reports process-local live owner handles for diagnostics. `memory.text` appears in the effects report; it does not require an external-resource grant.
- Owners cannot be copied. Move clears the source; a moved var can be initialized again. Borrows freeze the owner and permit mutation only through an exclusive loan. A synchronous function may take or return Text by ownership transfer. Use move for a named owner, or a fresh owned result. No aggregate Text payloads, escaped loans or discarded owning temporaries.
- Normal scope exit, early return, loop iteration and replacement release owned handles. Cleanup of moved slots is a no-op. Runtime trap exits the process rather than unwinding.
- Native runtime holds UTF-8 in a safe Rust handle registry; identifiers are monotonically allocated and stale/invalid/double-release handles terminate with TERN-R0501. Limits: 1 MiB per Text, 64 MiB total logical payload, 1,024 live objects (not a total process RSS limit). No raw heap addresses exposed to TernScript code.
- Synchronous native and Wasm functions only. Asynchronous calls reaching Text are rejected. Wasm host has independent per-instance monotonically allocated positive i64 handles and the same logical payload/live-count caps, checked UTF-8/static pointer access; no owners may escape any exported synchronous invocation. Trap in a Text-using instance or disposal clears the registry and UI/API callbacks. Legacy copy-only instances retain their prior recoverable callback error semantics. No implicit conversion to static String, no arbitrary FFI or general dynamic aggregates.

### Typed JSON HTTP contracts (alpha.7, native)
- `http.serve_json(port:Int,prefix:String,handler,max:Int)->Int` requires a local synchronous `fn(Int)->T`. `http.serve_json_post` requires `fn(Int,R)->T`, where R is a named record containing only Int/Float/Bool. A literal bounded canonical prefix is required, followed by / and a canonical nonnegative signed-64-bit decimal id.
- T must be Int, finite Float, Bool, static String, a fixed scalar Array, a scalar record, scalar Option, or scalar Result. Option encodes null or payload; Result encodes exact one-property ok/err object. Serialization uses typed LLVM adapters and bounded serde_json output sink, not unchecked string concatenation. Nonfinite floats or oversized output fail closed with 500.
- POST requires application/json (optional charset=utf-8), Content-Length, <=16 KiB, exact unique fields with types validated; no unknown/missing/mistyped fields. Request scalars copied into typed record without borrowing network storage. No Text/String request data in the ordinary numeric endpoint (see alpha.11 nested copyable inputs and alpha.12 dedicated Text endpoint), generic HTTP Response in typed callbacks, or nested HTTP listeners reachable from a typed callback. 200 is the typed success status; Result variants are JSON data, not HTTP statuses.
- `ternscript contracts` exports JSON Schema 2020-12 request and response contracts, method, route, id and port metadata; same contract in context JSON. Tern Int is signed 64-bit; official JS client limits number data to safe JS integers and accepts canonical BigInt/string for path IDs.
- Alpha.12 distinct `http.serve_json_text(port,prefix,handler,max)` requires `fn(Int)->Text`; `http.serve_json_text_post` requires `fn(Int,Text)->Text`, with exact JSON body `{"text":"value"}`. Strict UTF-8, unique field, no embedded NUL. The adapter copies the decoded bytes into a unique owner, transfers it to the handler, emits the returned Text as a JSON string and releases it even on a failed serialization. Same manifest/listen grant and body/response caps; no borrowed network String, nested owned payloads or Wasm Text ABI. JS contract client can use the exported string schema; NUL rejection is enforced by HTTP runtime.
- Native loopback transport: HTTP/1.1, connection closes after one request, strict framing and duplicate-header rejection; 8192 header bytes, 16384 body bytes, 65536 output bytes, 3 seconds total read/write deadlines individually and 30-second idle accept. Callback execution not preempted. No HTTP/2, TLS, upgrade, chunking, streaming, keepalive, cross-origin or public access, general middleware or authentication.

### Persistent TernDB (native Linux alpha.8)
- `db.open_store("name")->Int` requires a static ASCII logical identifier (first letter, then letters/digits/_/-, 1..64). Root permissions.database_store must match exactly and no other store name may be reachable in a compiled project. Explicit operator TERN_ALLOW_DB_STORE and TERN_DB_STORE_DIR grant only the chosen name/location. Store effect propagated conservatively; async tasks cannot reach any SQL. Packages may not grant their own persistence.
- Alpha.13 owned Text parameter and query bridge (native): `db.bind_text_owned(sql:String,value:Text/loan)->Int`, `db.bind_int_text(sql:String,id:Int,value:Text/loan)->Int`, `db.query_text(sql:String)->Text`, `db.query_text_int(sql:String,id:Int)->Text`, `db.query_text_owned(sql:String,value:Text/loan)->Text`. Named owner/loan required for dynamic parameters, borrowed non-consumingly; SQL remains static String and statement prepared with bound parameters. Text inputs and results limited to 65,536 UTF-8 bytes, no embedded NUL. Query requires exactly one row/column of SQLite TEXT storage class, read-only single statement, valid UTF-8. Missing row, NULL, numeric, BLOB, multiple rows/columns, invalid UTF-8, oversized output and invalid statement trap TERN-R0301 (exit 72); oversized input traps TERN-R0501 (exit 75). No implicit conversion, no fallback or NULL sentinel. Query returns a fresh independent owner, must be consumed by binding/return/owning argument. Existing grants, limits, authorizer, migrations, durability and no async/Wasm apply. The typed Text plan includes these database operations.
- One initialized DB per process. Existing memory-only grant remains supported. Persistent mode uses in-memory SQLite and 4MiB snapshot images. Reopening same active store succeeds; switching after initialization is denied.
- `db.migrate(version:Int,sql:String)->Int` requires literals: 1..10000 continuous versions, SQL 1..8192 UTF-8 bytes. Migration runs multiple permitted statements in one transaction with protected metadata and SHA-256 of exact SQL. Returns 1 applied or 0 unchanged, errors terminate with TERN-R0301 / exit 72. `db.version()->Int`; `db.bind2_int(sql,a,b)->Int` and `db.query2_int(sql,a,b)->Int` use prepared statements.
- Persistent normal SQL permits DML/read only; DDL limited to migration create/drop tables/indexes and permitted SQL operations. User BEGIN/COMMIT/ROLLBACK/savepoints, PRAGMA, ALTER, attached DB, virtual tables, extension loading, triggers/views/temp schema and reserved __tern_ names denied. Each successful standalone write publishes a synced snapshot; migration is atomic across its statements. SQL errors or snapshot failures terminate (no successful write reported).
- Operator directory must be canonical absolute, owned by process UID, mode 0700, with no symlink components. Snapshot/lock files regular owned single-link 0600; lock held until process exit, atomic replacement from private temp file; checksum and image/schema integrity checked. Not an OS sandbox or protection against same-UID malicious modification. File format envelope TERNDB1 NUL magic + 32-byte SHA256 + bounded SQLite image, not plain SQLite. Power-loss testing not yet certified.

### Host-mediated typed frontend API (Wasm alpha.9)
- Import std.api. get(alias:String literal,id:Int,callback)->Int, post(alias:String literal,id:Int,request:Record,callback)->Int, cancel()->Int. Local synchronous callback fn(Int status, T response)->Unit. T can be Int/Float/Bool or record with Int/Float/Bool fields. POST request is a record of these types. No API call within native task groups. No strings/nested payloads or implicit auth in this subset.
- The root permissions.api_contracts.<alias> table binds a simple regular 64KiB maximum project-local backend contract JSON filename and endpoint index 0..63. Compiler compares exact generated schemas and declared method, status 200 and literal canonical path; no contract, mismatch, unknown alias or unsupported type is a compile error. Up to 16 aliases/64 call sites; embedded metadata bounded 64KiB. Packages cannot self-grant. Context JSON includes client_api and transitive network.contract effect.
- start result 0 accepted, 1 pending/busy, 2 invalid request data; invalid capability traps. Host owns pending tokens; callbacks deferred and never carry raw response pointers. Status 0 success/1 network or schema error/2 local cancellation/3 timeout. Failed callback receives zero initialized typed response. One pending request per alias, max eight per instance, deadline 5s; suppress late results and cancel before dispatch/disposal. Server side effects may complete after local cancellation; check server before retry.
- JavaScript host must independently grant exact backend endpoint schema and same origin; browser differing origin rejected, no automatic redirects; current JSON client restricts numeric Int data to JS safe integers while path IDs are canonical BigInt. Request bytes <=16KiB, response stream <=64KiB. No arbitrary URL input or raw browser pointer/JS eval in TernScript.
- ui.input(parent,id,initial:Int), ui.input_int(id)->Int and ui.enabled(id,Bool) create/read restricted number inputs and control button/input enabled state, all inside explicit granted root. 

### Nested copyable aggregate values (alpha.10)
- Record fields may be copyable scalar, nominal record, fixed Array, Option or Result. Alpha.51 supports direct bounded nested copyable Array/Option/Result payloads (e.g. Array<Array<Int,2>,2>, Option<Array<Int,3>>, Result<Option<Int>,Int>). Each nested payload uses a canonical 63-bit compact prefix type tree with fixed-width record identities and array lengths, no heap allocation/global interner. Annotation/inference depth and by-value layout depth <=12; aggregate layout <=8192 words/nodes, arrays <=1024 elements, up to 1024 nominal records across modules. More complex shapes may still require named record fields. Heap/affine/loan/Unit/Response payloads forbidden. Recursive inferred by-value type graphs rejected; direct Option<Option<T>> is valid in native/Wasm computation but not typed JSON contracts because null cannot distinguish Some(None) from None. Full generalized user-defined generics, affine aggregates and lifetime polymorphism remain unsupported.
- Forward nominal definitions allowed; recursive by-value layout (including zero-length arrays and Option) rejected. Per-program max 1024 nominal records, per-record max128 fields, arrays max1024 elements, layout max8192 conservative eight-byte words (64KiB), nesting depth max12, expanded layout/schema node cap8192 counting zero-length container item structure. Typed JSON route count64, combined response expansion32768 nodes.
- Constructor requires each field exactly once with exact type; assignment and field access use nominal identity, exact array length and exact variant payload, not just aggregate category. Arrays and records copy by value. Chained var locations `outer.rows[i].field=...` evaluate indices once left-to-right, checked before RHS; no copyback, mutability root required, immutable roots/invalid indices fail closed. No compound assignment to aggregate sublocations yet.
- Explicit generated stack slots per function bounded to conservative 256 KiB at codegen. Wasm link stack reserves 1MiB; LLVM spill/ABI overhead and recursion are not fully bounded, untrusted programs not sandboxed.
- Option/Result matching copies active scalar/record payload; inactive data zero initialized. Public module annotations may refer to own nominal records; exports can be consumed via inference and passed through same-nominal signatures. In alpha.63 project source, `pub struct` additionally exports a nominal name for `alias.Type` annotations or `alias.Type(field:value)` constructors. Record names are private by default; no implicit transitive re-export or structural conversion. Multiple aliases of one resolved module share nominal identity. Imported types work in nested copyable aggregates and typed contracts; layout bounds remain unchanged. Project parser uses bounded local placeholders resolved only by the module loader before checking/codegen; standalone parsing cannot resolve external types. The bound of 1024 local record/qualified-reference IDs and 1024 final nominal records is enforced. Locked packages may expose their own public structs without acquiring permissions or new import rights.
- JSON/schema export recursively serializes new checked copyable values; nested request bodies and Wasm API payloads still restricted to flat Int/Float/Bool records and checked scalar response values. Unsupported shapes fail compile.

### Recursive copyable numeric JSON wire (alpha.11)
- POST body remains a named record; its copyable nested Record/Array/Option/Result types may contain Int/Float/Bool leaves. Native typed GET/POST returns already support static String; Wasm API request and callback response values may be scalar or nested record/array/variant with numeric/Bool leaves only. Recursive String/owned/loan payloads deliberately rejected. No unbounded collections.
- Wire ABI is deterministic i64 words: integer signed bits, Float bits, Bool 0/1; record declaration order, fixed array order; Option tag (0 none/1 some) followed by payload; Result tag (1 ok/0 err) followed by both payload slots. Inactive payload words zero. Max 8192 words under existing layout limits. Native adapter copies and reconstructs checked typed values; raw request pointers never exposed. Wasm host copies before await, verifies token/index and reconstructs typed callback fields; external endpoint grant must match metadata v2 word counts independently derived from schema. Old metadata version incompatible with new host by design.
- Strict JSON request and checked client response reject duplicate keys at any depth including escaped duplicates, extra/missing fields, array length mismatch, tag mismatch, nonfinite numbers and lexical fractional/exponent Int forms. Native accepts full signed 64-bit Int; JS restricts data integers to exact safe range. JSON Option null/active value, Result single exact ok/err property. Arrays and object fields capped 1024/128; input parser depth32 and nodes8192 in addition to checked layout depth12, request 16KiB/response64KiB, existing deadlines.
- Browser JS contract client parses JSON response strictly with numeric lexemes retained for schema validation and well-formed Unicode strings, rejects last-key-wins/rounded Int ambiguity. Native static legacy JSON route returns 500 for invalid/duplicate JSON output. No claim of full browser or external security certification.

### Wasm owned Text and UI text controls (alpha.14)
- `ui.input_text(parent:String,id:String,initial:String)->Unit` creates a scoped text input, initial single-line valid UTF-8 <=16 KiB, explicit root and existing component/ID limits. `ui.read_text(id:String)->Text` reads only a text input inside granted root, copies a well-formed single-line value <=16 KiB into a fresh owner, rejects NUL/unpaired surrogate/oversize; DOM code-unit maxLength is not relied on as byte enforcement.
- `ui.set_text_owned(id:String,owner:Text/loan)->Unit` requires named live owner/loan, non-consuming read; writes only textContent, <=64 KiB UTF-8. UI/heap effects where appropriate. No HTML evaluation, no dynamic scripts, no Text state retained across calls. Compiler and host still fail closed on owned Text in generic numeric API request/response ABI; alpha.15 adds dedicated Text transport.

### Dedicated Text frontend API (Wasm alpha.15)
- `api.get_text(alias:String,id:Int,callback)->Int` / `api.post_text(alias:String,id:Int,body:Text/loan,callback)->Int`. Static root alias and local synchronous `fn(Int,Text)->Unit` callback required. POST body named live Text/loan, not temporary or consumed; scalar ID evaluated first and ownership checked afterward. Request schema exact single text field; response exact JSON string. No aggregate-owned payload or static String substitution. Numeric API remains separate.
- Independent runtime grant exact endpoint and same origin, including method/path/status/id schema. Numeric-only embedded metadata v2; mixed metadata v3 names transport words/text, text has zero wire words and no word decoding. Start copies bounded UTF-8 into immutable request data before async dispatch, returns 0 accepted/1 busy/2 invalid; one pending per alias, max eight, 5s deadline and 16KiB encoded body/64KiB response. No NUL/unpaired surrogate, no retained Text handle or Wasm request pointer.
- Completion token scoped to site and callback; one-time take creates fresh Text owner inside synchronous invocation. Callback status 0 success owns response; 1 error/2 cancel/3 timeout owns empty Text. No owner escapes invocation; error trap closes Text instance, cancels pending operations and clears registry. Local cancel cannot roll back accepted server mutation. Exact contract and typed data do not provide authentication or authorization.

### Static native multi-route table (alpha.16)
- `http.serve_routes(port:Int,max:Int,mode:String,prefix:String,handler,...)->Int`: 1..16 literal mode/prefix and local synchronous handler triplets; mode exactly GET, POST, GET_TEXT, POST_TEXT. Same signatures and schemas as respective dedicated endpoints. Handler references not function values. Duplicate method/prefix (even between numeric/Text variants), invalid or nonliteral prefixes, unsupported mode, wrong arity/types and nested listener effects rejected; all endpoints exported in contract. Compile port allowlist and explicit runtime TERN_ALLOW_LISTEN grant required.
- Compiler emits static C-layout table, validated at startup; numeric versus Text adapter slots exclusive, schema only numeric POST, bounded parse once. Transport reads strict HTTP/1.1 with 16KiB POST JSON, 8KiB headers, 64KiB response, deadlines and connection caps. Framing validation precedes routing. Last slash separates literal exact prefix from canonical nonnegative signed64 id. Unknown prefix 404, malformed id for known prefix 400, unsupported method for known valid path 405 with Allow GET/POST/GET, POST. GET /health fixed 200. No percent decoding, wildcard path, middleware, public/TLS, keepalive, or concurrent handler execution. Single-route and legacy APIs unchanged.

### Atomic persistent application transactions (native alpha.17)
- `db.transaction([Int[,Int]],callback)->Int`: one to three arguments total, local synchronous fn with exactly zero, one or two Int parameters and Int return. Static local function only; no arbitrary callback object/closure. Persistent store effect plus matching root grant, opened idle store required at runtime; memory-only rejected. Integer arguments evaluated before begin. Transaction status 0 commits and durably publishes one snapshot; any nonzero signed status rolls back and is returned unchanged.
- Compiler checks transitive effect graph: no nested transaction, open_store/migrate, network/UI/API, task/timer/channel, async, recursive call chains or loops in this restricted callback subset. Read/query/bind Text/Int and read-only version allowed, along with normal nonblocking synchronous scalar/Text computations. User SQL transaction control and reserved metadata restrictions unchanged.
- Runtime sets owner thread and active state under INTERNAL begin, drops DB mutex before invoking the compiler-generated callback, verifies active state and ownership at each DB operation/return; per-transaction ≤256 DB operations, elapsed checks 5 seconds, existing per-statement limits. Standalone writes persist normally; writes inside active transaction do not publish snapshots. On status 0, INTERNAL COMMIT then single checked snapshot; nonzero INTERNAL ROLLBACK without snapshot change. No request-isolated recovery for fatal SQL/trap/process failure, no rollback of external effects, no guarantee on power-loss/rename-sync ambiguity, general CPU preemption or multiwriter/threaded transactions.

### Authenticated multi-route (native alpha.18)
- `http.serve_routes_auth(port,max,mode,prefix,handler,...)->Int` shares the verified static route table and same signatures/schemas as `serve_routes`. Additional effect network.auth and explicit root `permissions.network_bearer=true` required; package manifests cannot grant it themselves. Contract endpoint includes `"authentication":"bearer"`. Direct Wasm grant/binding and plain JS contract client refuse operator-authenticated endpoint; implement operator-authorized server-side gateway instead.
- Separate operator environment `TERN_HTTP_BEARER_FILE` selects a single canonical absolute file. Linux anchored no-follow path, owner0700 parent, owner0600 regular single-link file, bounded read of exactly 64 lowercase hex chars with optional newline. Invalid/missing file or listen grant returns 77 and never binds. No token value exposed to TernScript. Startup reads once; restart rotates. Existing ordinary listener unchanged.
- Strict HTTP header parsing first; one Authorization header with case-insensitive Bearer scheme, one space, exact token. Pinned subtle constant-time content comparison of 64-byte tokens (syntax/length checked separately). Missing/wrong credential 401 and WWW-Authenticate: Bearer before further body reads and application dispatch; duplicate or bad framing headers 400. Health also authenticated. The initial bounded header read may buffer some body bytes but does not decode or dispatch them before auth. Existing body/response limits and loopback-only binding remain. Plaintext loopback not a public TLS server.
- Optional environment `TERN_HTTP_ACCESS_LOG=1` emits JSON metadata on stderr: per-listener sequence, status, response bytes, duration_ms, protected and written; no raw URL, headers, body, token, or peer identifier. Not a general authentication/authorization/rate-limit stack.

### Native TLS route listeners (alpha.19)
- `http.serve_routes_tls` and `http.serve_routes_tls_auth` share the 1..16 static route table. Explicit root `permissions.network_tls=true`, matching port and operator grant, plus network_bearer for TLS auth. Effect network.tls, endpoint metadata `"transport":"https"`. Frontend grant exact marker and HTTPS origin enforced; no silent downgrade; operator bearer routes still denied to direct Wasm/client.
- Operator TERN_HTTP_TLS_CERT_FILE and TERN_HTTP_TLS_KEY_FILE use same canonical absolute private file traversal (parent0700, owner0600, regular single-link; no symlink/FIFO/hardlink), bounded PEM files 128KiB certificates/16KiB key, up to 8 certs and exactly one unencrypted supported key. Rustls with ring/classical provider, validates key/cert pairing at startup (client verifies trust/expiry/hostname), TLS1.2/1.3, HTTP/1.1 ALPN, no early data/resumption. Invalid/missing configuration or grant returns 77 before binding. No plaintext fallback.
- Underlying socket recomputes absolute remaining timeout before every TLS network read/write, 3s handshake, separate 3s read and write phases, bounded TLS buffer and existing HTTP budgets. Handshake failure closes connection without HTTP plaintext; returns status0 in optional metadata logs, connection counts toward limit. Successful response writes close_notify under write deadline. Still loopback only, no public deployment, native HTTP2, ACME, client-cert auth, user identity, general async or CPU preemption.

### Bounded parallel native transport (alpha.20)
- Operator environment TERN_HTTP_WORKERS accepts exactly one ASCII digit 1..8; unset means 1, invalid returns 64 before bind. No new source language construct or application permission. Existing root and runtime listen/auth/TLS grants unchanged.
- Each transport slot owns one accepted socket, handles independent TLS handshake and strict HTTP framing/auth/read/write phases. At most N accepted in-flight connections; OS backlog is separate. Bounded channels transfer owned parsed Request and one reply; no socket or application pointer crosses the boundary. A single dispatcher on the original thread executes every application callback serially, including all native Text and SQLite state operations. Dispatch is ready-order, not FIFO acceptance order. No general async or preemption of application code.
- Connection cap counts all accepted connections; accepted work drains and workers join before normal return, including failed handshakes and unauthorized requests. 30s idle expiration only when no active connections. Each network phase remains 3s; waiting for serial application dispatch is not wall-clock CPU-budgeted. Metadata logs use acceptance sequence and completion order; slow clients occupying every slot can delay new clients.

### Dynamic affine List<Int> (native alpha.21)
- List<Int> is a separate owning type with true dynamic vector allocation. Only Int payload allowed; nested List or List of other types rejected. `use std.collections` exposes list()->List<Int>, clone(owner/loan)->List<Int>, len(owner/loan)->Int, get(owner/loan,index:Int)->Int, push(var/mutable loan,value:Int)->Unit, set(var/mutable loan,index:Int,value:Int)->Unit, pop(var/mutable loan)->Int, clear(var/mutable loan)->Unit, live()->Int. Explicit move, consumption by function argument/return, lexical borrow, and deterministic cleanup follow the affine heap-owner rules. Loan types cannot be annotated or escape. Collection operands must be named owners or loans. All scalar arguments evaluated left-to-right; owner revalidated after their evaluation; bounds checked at runtime before indexing (set's scalar value is evaluated before runtime index check).
- Native arena uses negative i64 IDs never reused, zero moved/released sentinel; positive Text IDs cannot alias. Max131072 elements/list, max1024 live, total vector reserved capacity 8388608 Int elements (64MiB), checked geometric reserve with fallible allocation. Registry, allocator and transient allocation overhead not included in the capacity cap. clear frees vector allocation; pop retains capacity. No general iterator or dynamic index syntax; get/set checked, pop empty traps, runtime TERN-R0502 native exit75. Wrong kinds/forged/stale handles trap independently at ABI. No owned List in copyable aggregates, HTTP JSON wire, or async frames. Alpha.21 native implementation; see alpha.22 Wasm parity below. Effect memory.list is transitive; no new external permission.

### Wasm List<Int> parity (alpha.22)
- Same compiler checks and collections.* ABI as native, with explicit allowlisted imports. Each host instance has its own negative signed i64 handle namespace, monotonically decreasing without reuse; no owner state escapes a synchronous invocation. Values remain BigInt exact signed64, stored in a BigInt64Array (not Number[]). Separate Text and list registries; list inputs validate i64 type/argument count and valid handle; index checked in BigInt before bounded Number conversion.
- Same capacity budgets as native: 131072 per list, 8388608 reserved i64 elements total, 1024 live. Geometric grow with preallocation budget check, clone copies only live elements, clear releases backing buffer, pop retains it and returns Int or traps empty. JS engine/temporary old+new allocations may exceed logical charged capacity; no RSS guarantee.
- On any trap in a module using Text or List resources or on owner escape, host disposes instance, clears both registries, removes listeners/components, cancels pending API operations and suppresses late callbacks. No cross-invocation owner retention, no generalized List in API/DB/Wasm persistent state/async frames. Numeric-only callback behavior unchanged. This is not a general hostile-Wasm CPU sandbox.

### Concise collection forms (alpha.23)
- collections.list(v1,...,vn), 0..1024 Int expressions, creates List<Int>; evaluate each exactly once left-to-right, prior to allocating the owner, then append in order. Creation still subject to runtime list count/capacity limits. A scalar argument may consume another owner with explicit move; no implicitly copied owner.
- For a known List<Int> or lexical List loan, len(v) and v[i] require a named live binding, exact Int index; owner live before/after scalar index evaluation. v[i]=rhs requires var owner or exclusive mutable loan. Index evaluated once, checked before RHS side effects; owner revalidated by ownership pass after each scalar expression; runtime set checks bounds again. No nested list indexing places or compound indexed assignment in this subset. Fixed array/record semantics unchanged. Invalid indexing still TERN-R0502 on both targets.
- collections.try_get(v,i)->Option<Int>: named owner/loan, signed Int; None for negative or index>=len. collections.try_pop(var or mutable loan)->Option<Int>: None if empty, otherwise removes final element and returns Some(value). Invalid handle/ownership is never converted to None. Compiler emits a bounds branch and only calls old checked get/pop on valid path; inactive Option payload zero. Exact signed64 extrema remain representable. No new runtime pointer or aggregate FFI; no generalized concurrent application mutation assumption (native callbacks are serial).

### Typed scalar List<T> (alpha.24)
- List<Int>, List<Float>, List<Bool> are supported on both targets; List<String>, nested List, records and generic parameter syntax beyond these scalar types rejected. Typed constructors collections.list(…) for Int, collections.floats(…) for Float, collections.bools(…) for Bool; exact homogeneous args 0..1024, before allocation. No implicit conversion between scalar kinds. Type annotation, consuming function signature, owned return, loan, clone and move preserve exact element kind.
- len returns Int, indexing/get/pop return T, push/set accept T, index Int, try_get/try_pop return Option<T>. Existing mutability, ownership and pre-RHS bounds rules retained. List live count shared across all three element kinds.
- Tagged raw-word runtime ABI: kind 0 Int, 1 Float, 2 Bool. Float LLVM bitcast binary64 to/from i64; Bool zext/validated 0 or 1, then icmp decode. Runtime independently validates kind per handle and per operation, wrong kind or malformed Bool word traps TERN-R0502. Negative IDs shared across kinds, zero moved, separate positive Text handles. Old Int-only ABI wrappers require kind 0. Native Vec<i64> and Wasm BigInt64Array use same 8-byte word allocation, 131072/list,1024 live, total reserved 8388608 words shared. Logical capacity excludes metadata and transient allocations; no full RSS guarantee. Float bits survive storage, including signed zero and NaN; language IEEE arithmetic semantics unchanged. List owners not permitted in copyable aggregate, wire or async frames; Option<T> scalar result remains copyable.


Native HTTP operator limits: `TERN_HTTP_RATE_PER_SEC` and
`TERN_HTTP_RATE_BURST` accept canonical ASCII decimal 1..10000, burst
defaults to rate; burst alone is invalid. Unset rate means unlimited.
One listener-wide bucket consumes one token for each authenticated,
successfully framed request before route/schema dispatch, including health;
refill is monotonic with a bounded integer fractional credit. Empty 429 with
Retry-After: 1 never invokes a handler. `TERN_HTTP_HANDLER_FUEL` accepts
canonical decimal 1..10000000 and is off when unset. A native HTTP-bearing
module charges a unit at each executed statement, synchronous function entry
and entered loop iteration. Charges outside the synchronous dispatcher are
no-ops. Exceeding fuel exits the whole process 76, not a catchable error.
These settings do not change compile-time permission grants; invalid
configuration returns 64 before bind. No guarantee of wall-clock limits,
recursion safety, recovery, transaction rollback, or public-service security.


Native `std.fs.read_text("basename") -> Text` has one literal ASCII
basename operand (1..64, alphanumeric first; letters, digits, underscore,
hyphen, dot thereafter). It is an affine creation operation, not String,
not a dynamic file handle. It requires root manifest `filesystem_read`
with up to 16 exact grants and separate operator `TERN_ALLOW_FS_READ`
comma-delimited exact allowlist, `TERN_FS_READ_DIR` canonical absolute
private directory owner0700. File is regular owned0600 single link, no
symlinks, at most 64KiB UTF-8 without NUL. Empty valid. Failure exits 77 with
TERN-R0503. Native Linux only; cannot be reached from HTTP callbacks, async
tasks or transaction callbacks even transitively. Package cannot self-grant.
No filesystem writes, arbitrary paths, directory listing or browser API.


Native `std.io.arg_count() -> Int`, `std.io.arg(index:Int) -> Text`
and `std.io.read_stdin() -> Text` use explicit root manifest
`process_args=true` or `stdin_read=true`, respectively, and separate
`TERN_ALLOW_ARGS=1` / `TERN_ALLOW_STDIN=1` operator grants. Native main
validates user argv (excludes executable path), maximum 64 arguments,
16KiB each and 64KiB total, strict UTF-8. Snapshot is immutable process
input; each arg call creates a fresh owner; invalid index traps.
Stdin reads until EOF at most 64KiB valid UTF-8 without NUL, empty allowed;
re-read at EOF produces empty Text. All failures exit 77 with TERN-R0504.
No arbitrary environment or subprocess API. Not permitted on Wasm or
transitively in async, HTTP or transaction callbacks. No package self-grant.
`ternscript run FILE -- ARGS` forwards exact OS arguments without shell
interpolation. Other main functions retain the prior ABI. No stdin time
limit or public service guarantees.


Native `std.json.valid(doc: Text/loan)->Bool`,
`exists(doc,path:String)->Bool`, `is_null(doc,path)->Bool`,
`get_int/get_float/get_bool/get_text/size(doc,path)` and `quote(doc)->Text`
operate on a non-consuming named Text binding or lexical loan. No implicit
coercion. Parse whole document per call, 64KiB input, unique object keys at
all depths, max depth32, nodes8192, fields128/object, elements1024/array.
Pointer syntax: empty root or slash-separated UTF-8, maximum256 bytes and
16 segments, ~0 -> tilde and ~1 -> slash, no URI decoding. Exact object key,
canonical array index (nonnegative ASCII decimal, no leading zeros or
overflow). Valid returns false for malformed or oversized document; exists
returns false for a missing path, true for null. Other queries require
existing value, strict expected type. Int only parsed signed64 integer
(no decimal/exponent/-0); Float finite IEEE binary64 number conversion.
Text must have no decoded NUL; quote escapes one Text as JSON string and
limits both input/output64KiB. Returned Text is a fresh owner. Invalid
document/path/type/budget exits75 TERN-R0505 except valid and exists
semantics above. Invalid owner remains Text runtime error. No ambient authority; native Linux and WebAssembly support from alpha.30; no arbitrary mutable JSON DOM.


Wasm std.json (alpha.30) has the same bounded input, pointer and typed-result
semantics through strict independent host imports. Exact signed64 Int uses
raw integer lexical token -> BigInt, not JS Number. Float uses finite
binary64; native serde_json float_roundtrip conversion enabled. Host
validates JSON import arity, live Text owner and i32 path pointer, and aborts
heap-bearing instance on failure instead of native process exit75.
Malformed/oversized documents return false from valid, invalid owner still
traps. All owned return values have ordinary synchronous Text lifetime and
quotas. JSON operations are pure and require no ambient I/O grants.

### Text scalar conversions (alpha.39)

- `text.from_int(Int)->Text`: exact canonical decimal signed64, fresh owner.
- `text.from_bool(Bool)->Text`: exactly "true" or "false", fresh owner.
- `text.parse_int(named Text/loan)->Option<Int>`: requires canonical
  signed64 ASCII decimal, "0" or optional minus and nonzero first digit,
  <=20 bytes, no plus/leading zeros/negative zero/non-ASCII/whitespace;
  overflow/malformed returns None.
- `text.parse_bool(named Text/loan)->Option<Bool>`: exactly lowercase
  "true"/"false"; other content is None.
- `text.trim(named Text/loan)->Text`: fresh owner with leading/trailing
  ASCII space/tab/CR/LF removed only; preserves Unicode spaces.
- All obey the existing affine lifecycle, bounds and named live-owner
  checks. Parse returns zero inactive payload; invalid owner is not None.
  Scalar constructors evaluate their argument once. Available on native
  and Wasm, no new manifest permission.

### PostgreSQL scalar driver (alpha.41)

Import std.db. Native Linux synchronous standalone only:
`db.pg_open("ledger") -> Int` (0 on success);
`db.pg_query("SELECT ...") -> Int`;
`db.pg_query_int("SELECT ... WHERE id = $1::bigint", id) -> Int`.
The database name is an ASCII logical literal matching one explicit
database_postgres manifest grant and the independent exact runtime grant;
SQL is a nonempty NUL-free static literal (1–8192 bytes), with at most
one separately bound Int. These builtins emit native calls to the lazy
system libpq connector. The PostgreSQL effect is independent of SQLite,
and is not allowed in Wasm, tasks, HTTP, mixed SQLite programs or UI.
Errors fail-stop, not an Option or Result in this initial alpha. Driver
supports one row and one non-null PostgreSQL int2/int4/int8 result only.
Use database-side permissions; SQL may have side effects depending on
server privileges. See examples/postgres/README.md.

### Redis key-value driver (alpha.42)
Import std.db, native synchronous standalone scalar programs only.
`redis_open(profile: String) -> Int` returns 0; `redis_set_int(key: String, value: Int) -> Int` returns 1;
`redis_get_int(key: String) -> Int` requires a canonical signed64 value;
`redis_exists(key: String) -> Int` returns 0 or 1. Literal ASCII profile
and key, 1–64 bytes, leading letter and remainder alphanumeric, underscore
or hyphen. Runtime prefixes each key with profile + colon. Independent
database_redis manifest/effect/operator grant. Failure exits 72
(TERN-R0303), including missing key. The exists/get pair is not atomic.
No arbitrary RESP, raw command, other targets or mixed runtime effects yet.

### TernUI static class attributes (alpha.43)
`ui.set_classes(id: String, classes: String) -> Unit`, Wasm only, with
the existing ui_dom manifest grant and explicit runtime DOM root.
Both arguments are literal. ID: leading ASCII letter/underscore,
1–64 bytes, remaining letters/digits/underscore/hyphen/dot.
Classes: empty or single-ASCII-space-separated list of at most 32 unique
tokens, total <=512 ASCII bytes, each 1–64 bytes. Leading character
alphanumeric, underscore or hyphen; subsequent characters may include
dot, colon, slash, percent. All else is denied. Host validates independently
before setting exactly the class attribute on a scoped node; no raw HTML,
arbitrary selectors or arbitrary style assignment. Supports ordinary
Tailwind static utilities and literal alternatives in callbacks; does
not support Tailwind arbitrary-value brackets through this API. CSS is
compiled separately; no Tailwind runtime or special compiler plugin.

### SQL extension (alpha.44)
`db.pg_exec(sql) -> Int` and `db.pg_bind_int(sql, value) -> Int`
accept nonempty NUL-free literal SQL 1–8192 bytes, zero or one
separately prepared Int parameter, require database_postgres_write=true
and operator matching TERN_ALLOW_PG_WRITE plus normal pg_open profile.
Result must be one command completion; nonnegative affected count
or 0 for command without count. Fail-stop on ambiguity, no automatic
retry. Explicit BEGIN/COMMIT/ROLLBACK supported by PostgreSQL; closing
an open transaction rolls back uncommitted work. Existing read query
interface remains separate.

`db.maria_open(name) -> Int` and `db.maria_query(sql) -> Int` require
database_mariadb manifest plus TERN_ALLOW_MARIA profile, private CA,
password and independently verified expected leaf certificate. Native Linux
standalone scalar only. Profile literal ASCII name, SQL literal
1–8192 bytes, one exact non-null integer field, generic failure
TERN-R0304. Independent effect database.mariadb. No write/bind, HTTP,
other targets or mixed runtimes yet. Connector/C ABI 3.4.10 tested
against MariaDB 11.8.9 only.

### MariaDB prepared extension (alpha.45)
`db.maria_query_int(sql, value) -> Int`: one literal SQL with exactly
one native Int placeholder `?`; returns one non-null signed64 integer.
`db.maria_exec(sql) -> Int` (zero parameters) and
`db.maria_bind_int(sql, value) -> Int` (one Int) return nonnegative
affected rows. Separate `database.mariadb.write` effect, manifest
`database_mariadb_write=true` and runtime matching
`TERN_ALLOW_MARIA_WRITE` profile. Shape checked before and after
execution. Query is restricted to SELECT followed by whitespace (optional
leading whitespace, no initial comment or WITH). All SQL literal 1–8192
bytes, no NUL. START TRANSACTION,
COMMIT and ROLLBACK are explicit commands, not automatic retry.
Standalone Linux and pinned Connector/C only; no HTTP integration,
dynamic SQL or multi-row materialization.

### MongoDB scalar documents (alpha.46)
`db.mongo_open(database) -> Int`, `db.mongo_get_int(collection, key) -> Int`,
`db.mongo_exists(collection, key) -> Int` (0 missing or 1 valid), and
`db.mongo_insert_int(collection, key, value) -> Int` (1 acknowledged).
First arguments are static ASCII literals 1–63 bytes, value is Int.
Exact BSON `{_id: string, value: Int64}` only. Manifest
`database_mongodb`, effect `database.mongodb`, operator
`TERN_ALLOW_MONGO`. Insert adds effect `database.mongodb.write`,
manifest `database_mongodb_write = true` and matching
`TERN_ALLOW_MONGO_WRITE`. Duplicate insert fails, no overwrites.
Generic TERN-R0305/72, hard watchdog may exit without diagnostic.
Standalone native Linux pinned C driver; actual MongoDB 7.0.50 only.

### Firestore local emulator profile (alpha.47)
`db.firestore_open(project) -> Int`, `db.firestore_get_int(collection,key) -> Int`,
`db.firestore_exists(collection,key) -> Int`, and
`db.firestore_insert_int(collection,key,value) -> Int`.
Static demo-* lowercase project and literal ASCII names; value is Int.
Exact Firestore integerValue canonical string, default database only.
Existence returns 0 missing or 1 valid. Insert returns 1 on confirmed
new document, duplicate fails. Effect database.firestore.emulator and
manifest database_firestore_emulator; explicit TERN_FIRESTORE_EMULATOR=1,
TERN_ALLOW_FIRESTORE_EMULATOR matching target and TERN_FIRESTORE_PORT.
Insert requires database.firestore.emulator.write effect,
database_firestore_emulator_write=true and matching TERN_ALLOW_FIRESTORE_WRITE.
Standalone native Linux emulator only, fixed loopback, no production
fallback, update/delete/generalized documents not implemented.

### Firestore cloud HTTPS profile (alpha.48)
`db.firestore_cloud_open(project,auth_mode) -> Int`,
`db.firestore_cloud_get_int(collection,key) -> Int`,
`db.firestore_cloud_exists(collection,key) -> Int`,
`db.firestore_cloud_insert_int(collection,key,value) -> Int`.
Literal non-demo project, mode exactly firebase_id or iam_oauth,
collection/key static ASCII, Int64. Effects database.firestore.cloud
and database.firestore.cloud.write. Manifest database_firestore_cloud,
database_firestore_cloud_auth, and optional database_firestore_cloud_write.
Explicit runtime TERN_FIRESTORE_CLOUD=1, TERN_ALLOW_FIRESTORE_CLOUD,
TERN_FIRESTORE_CLOUD_AUTH, private TERN_FIRESTORE_TOKEN_FILE, and
TERN_ALLOW_FIRESTORE_CLOUD_WRITE for insert. Same narrow document
shape and status semantics as emulator, distinct runtime mode with
no mixing/fallback, fixed verified HTTPS transport. Test-only controlled
TLS fixture; actual authorized Google service validation still needed.

### Conditional document mutations and Bool (alpha.49)
For prefixes mongo, firestore, firestore_cloud:
- `db.<prefix>_update_int(collection,key,expected,new) -> Int`
- `db.<prefix>_delete_int(collection,key,expected) -> Int`
- `db.<prefix>_get_bool(collection,key) -> Bool`
- `db.<prefix>_insert_bool(collection,key,value) -> Int`
- `db.<prefix>_update_bool(collection,key,expected,new) -> Int`
- `db.<prefix>_delete_bool(collection,key,expected) -> Int`
Collection/key remain literal ASCII, expected/new/value require the
named scalar type, no coercion. Typed read rejects wrong type; exists
recognizes valid Int64 or Bool. Mutation returns 1 on confirmation,
0 on no match or recognized stale condition; duplicate insert or
unexpected errors fail-stop. Update can never create a missing record.
Delete effect and independent manifest/runtime grants:
database.mongodb.delete / database_mongodb_delete / TERN_ALLOW_MONGO_DELETE;
database.firestore.emulator.delete / database_firestore_emulator_delete /
TERN_ALLOW_FIRESTORE_DELETE;
database.firestore.cloud.delete / database_firestore_cloud_delete /
TERN_ALLOW_FIRESTORE_CLOUD_DELETE, in addition to write scope.
Mongo compares exact BSON type, value and document shape atomically
(simple collation); Firestore matches strict old record and updateTime
in one-write Commit. No general query, multi-delete or actual production
Firebase validation. Standalone native only at this checkpoint.


### Contextual components (alpha.52)
- `ui.on_click_int(element:String,context:Int,handler:fn(Int)->Unit)`
  accepts a local synchronous callback and an evaluated signed64 context,
  copied at registration. A distinct typed dispatcher and bounded
  callback table (<=256 functions), i64/BigInt across Wasm/JS; no raw
  caller pointers or event payload inference. Existing on_click(fn()->Unit)
  remains supported. Shared listener capacity <=256 per instance.
- `ui.remove(id:String)->Unit` requires a generated subtree entirely
  within the granted root, rejects caller-owned elements or foreign
  element descendants before mutation, detaches exact listener registrations
  and bindings, recovers component capacity. Signal keys are application
  instance scoped and intentionally persist through subtree removal,
  not auto-dropped; dispose removes created elements/listeners and clears
  signals. Stale callbacks after removal/disposal or movement outside root
  cannot call Wasm. Initial run failure disposes generated resources.
  This is not a general untrusted-Wasm sandbox.


### Explicit routed native hydration (alpha.53)
- `GET_HYDRATE` in plaintext static-port `http.serve_routes`:
  synchronous fn(Int)->Text with exact strict document JSON
  `title`, `heading`, `paragraphs`, `counter` (signed64 integer).
  Same string/array/final HTML bounds as GET_PAGE, rejects missing,
  extra, duplicate, wrong-type or oversized fields; escaped literal
  contents only. Separate compile manifest network_hydrate + operator
  TERN_ALLOW_HYDRATE=loopback; unavailable in auth/TLS listeners.
- Returns fixed same-origin module URL and generated root/counter/button
  identifiers under separate hydration CSP (script-src 'self'
  'wasm-unsafe-eval'; hashed style; connect-src 'self'; no inline JS).
  GET_PAGE and SSG unchanged, scripts forbidden.
- Dev contract exports contentType=text/html and hydration=wasm; HTML
  still not accepted by JSON client. Dev proxy requires exact known
  response type, status and fixed CSP; only fixed private frontend
  assets allowed. No JSON grant exemption except explicit HTML-only
  hydration + UI DOM capability. Existing dev auth/TLS refusals preserved.
- Client attaches a scoped Wasm view to existing DOM, preserves exact
  Int64, disposes listeners on pagehide, remounts on persisted pageshow.
  DOM state is presentation only, never server authorization.


## Alpha.55 scoped authenticated principals
`http.serve_routes_tls_users(port:Int,max:Int,mode,prefix,handler,...)->Int`
uses a literal declared loopback port, 1..16 static route triplets and
mandatory native TLS. The synchronous handler's first typed argument is
`user:Int`, supplied by the authenticated runtime, followed by the path
`id:Int` and a checked record or owned Text for POST. Modes GET, POST,
GET_TEXT, POST_TEXT and GET_PAGE as prior (GET_HYDRATE remains plaintext
only). Original route APIs and signatures unchanged. Contracts declare
authentication=bearer, transport=https, principal=server and exact named
scope METHOD:/prefix. There is no externally supplied user argument in
the request schema. No new browser direct auth; dev and Wasm client
grant denial preserved. Root permissions.network_listen, network_tls,
network_bearer, network_users=true plus operator TERN_ALLOW_LISTEN,
TERN_ALLOW_USERS=loopback, existing TLS private file settings and
TERN_HTTP_USERS_FILE. No fallback to single bearer, plaintext or public bind.
Operator users file 1..64 lines: positive canonical Int64 unique ID, one
space, unique 64 lowercase hex bearer, one space, comma-separated exact
known METHOD:/prefix scopes (no duplicates) or "-" health only; optional
single terminal newline. Reordering routes does not change grants.
File maximum 160 KiB, same anchored private-file policy as credentials.
Authenticate all tokens before body via fixed-length constant-time comparison,
giving 401 for invalid, 403 for known forbidden scope before body and again
before callback. Authenticated GET health allowed all principals.
Per-user rate bucket per configured user on serial dispatcher, defaults
20 per second and burst 20, optional canonical
TERN_HTTP_USER_RATE_PER_SEC (1..10000) and TERN_HTTP_USER_RATE_BURST
(1..10000, requires rate). Authenticated framed requests to dispatcher
consume user quota first, then optional global rate/fuel. Transport
rejections do not consume dispatcher quota; 1..8 bounded sockets still
protect transport work. 429 when quota depleted. No process restart
persistence of buckets, dynamic user changes, identity provider, password
storage, sessions or OAuth. Native compiler adapters retrieve identity only
during scoped callback; runtime fails closed if called outside scope.
Database filtering by user must be explicit in application code.

## Compiler resource limit (next candidate)
Expressions have a structural root-to-leaf depth limit of 96 nodes, in
addition to the existing parser recursion and chain limits. Excess depth
returns TERN-E0101 rather than unbounded recursive analysis. Split complex
expressions into named intermediates. This does not limit program size by
number of source lines.
