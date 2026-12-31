# Owning Result design — alpha.68 development

Goal: broaden the same ownership safety from Option<Text/List> to fallible
operations, without an untyped runtime box or additional dependency. This
is a candidate design, not an implemented language feature.

- Define distinct owning Result type, not CopyShape or ValueItem. Payload
  variants may be Text/List<Int/Float/Bool> or scalar Int/Float/Bool/String
  (at least one owner). Start with explicit typed payloads only; no nested
  owning variants/records/arrays, borrowed fields, Unit/Response or wire/
  async/callback escape. Existing copyable Result unchanged.
- Contextual Ok/Err must consume a fresh owner or explicit move, or copy
  an ordinary scalar. Require explicit typed annotations at API boundaries
  and only consume owning variants via match move(variant). No auto-copy,
  raw handle conversion, inferred heap variant by accident, or ownership
  escape; a wildcard discards an active owning payload exactly once.
- Native/Wasm LLVM representation: tagged aggregate, inactive storage
  initialized to zero, active handle is nonzero; ordinary moved/reset
  slot can use a zero-initialized aggregate with both handles zero. Drop
  only heap payload fields through their exact runtime drop ABI; zero is
  no-op. Every transfer clears the whole old slot. Match transfers
  only selected typed payload. Scalar fields never passed to drop ABI.
  No additional allocation for the Result itself. Legacy IR parity required.
- Extend typed resource CFG with typed owning Result slot, construction
  variant carrying an optional typed ordinary-owner boundary, and consuming
  match with independent optional payload slots per branch; exact
  availability at joins, loops and returns. Keep ordinary heap ownership
  checker and resource CFG independent. Explicit checks for wrong payload,
  stale handles, same slot double move, invalid branch/edge and leak.
- Effects include a typed owning variant even if active scalar arm or
  no allocation. Transitive async/sync CPU restrictions must remain closed.

Verification gates: direct Rust validator/property tests, typed AST positives
and rejects, native/Wasm three profiles plus mixed typed Lists, early return,
assign/move/child calls, wildcard/drop live checks, branches/short-circuit,
loop exact joins, explicit module and locked package; negative copy/move/
borrow/type/escape/wire/async cases. Affected regression and byte-identical
alpha.67 baseline, full verified release gates. Keep .67 remote main intact
until the next authorized checkpoint .72; local development branch only.

## Implemented development stage
- Owning Result type now accepts two explicitly typed payloads, one or
  both owners, separate from CopyShape. Scalar kind identity is retained
  in the CFG variant shape. Tag/fields use zero-initialized aggregate,
  typed drops skip inactive zero fields, moves clear all fields; 3-word
  conservative explicit stack budget for the aggregate.
- Existing owning Option checker generalized to both variants with exact
  joins. MatchResult transfers typed owner boundary only on its own arm;
  ordinary scalar values remain the semantic checker's responsibility.
- 26 targeted Rust affine tests passed (12 previous+6 Result graph tests,
  5 previous+3 typed Result AST cases), compiler Clippy passed, 112 actual
  emitter/link/run/denial operations with 24 real native/Wasm executions
  linked to exact alpha.67 baseline runtime passed. Browser scalar preview
  negative test added. Full CLI/whole release verification pending.
