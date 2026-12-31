# Alpha.69 proposed next coherent milestone: recursive owning variants

Alpha.68 adds typed owning Result and retains separately typed owning Option.
Next remove the direct-payload limitation: bounded recursive combinations
of owning Option/Result, incl. Option<Result<Text,Int>>, Result<Option<Text>,
List<Int>>, and mixed nested variants. Reuse existing concise syntax and
consuming match. Avoid inventing a new syntax for field loans before a
representable lifetime model. Start with canonical bounded affine shape
separate from CopyShape (noncopyable bit-coded shape or checked arena ID).
Keep nominal copyable records unchanged; owned record destructure follows
once recursive drop and transfer are independently proven.

Required:
- Exactly one canonical identity per supported shape; preserve legacy
  existing Option/Result type names and deterministic IR for all older
  accepted programs. Bound shape size, depth and explicit stack allocation.
- Contextual constructors recursively type the payload, reject copying
  owning inner variants, allow fresh construction or explicit move.
  Consuming match transfers one exact active affine payload or scalar;
  wildcard recursively drops only live active owners. Zero representation
  of moved slots must make recursive drop idempotent (only user-unreachable
  invalid tag/empty state internal), no arbitrary handles.
- Generic resource CFG kind describes exact recursive shape. Construction
  and match transfer typed resources rather than separate Option/Result
  branches; check exact join/backedge and lexical cleanup. Test wrong
  shape, double consumption, deep/oversized types, stale loans, early return,
  nested match wildcard, nested calls, module and locked package.
- No owner wire serialization, no escape through copyable aggregate, no
  async heap across suspension boundary until a proven model. Native/Wasm
  three profiles plus cross platforms and complete regressions. Avoid
  claims of general-purpose MIR until actual LLVM lowering is driven by it.

## Regression fixture updates and scope

Four tests in the existing Option/Result stage and CLI suites now reject a
nested loan instead of formerly unsupported nested ownership. One separate
case in the nested-type suite now rejects `Result<Option<Ref<List<Int>>>,Int>`
instead of the newly supported `Result<Option<List<Int>>,Int>`; no unrelated
rejection was removed. Legacy IR remains unchanged in the measured corpus.

The existing List quota stress case has an unresolved intermittent Node
host timeout even on byte-identical alpha.68 output. The full List semantic
suite passed with the single stress case using the explicit opt-in baseline
engine mode. Default CI remains unchanged; see [evidence](list-engine-alpha69.md).
