# Alpha.71 candidate: bounded Wasm CLI fault reporting and shutdown

The old large List capacity trap intermittently exceeded the deadline in
Node 24.24.0. Alpha.69 had identical old/new Wasm and reproduced the old
failure, but could not prove engine cause. New local external diagnostics
during alpha.70 (no repository runtime changes):
- Existing CLI in pipe mode 4/5 exits normally (1 timeout); redirected
  file mode 5/5 exits. The timed-out pipe already had **complete exact
  expected stderr with TERN-R0502 List capacity budget exceeded and the
  131071 stdout prior to trap**. Process main thread sleeping in futex,
  two other remaining threads also futex. Thus the specific observed
  timeout is after correct language execution, not an infinite Wasm loop.
- External wrapper catches error and uses explicit process.exit(1): 16/20
  expected exits, 4 timeouts after expected output. Do not use hard exit.
- External wrapper catches error, writes the bounded existing error stack
  synchronously to stderr and sets process.exitCode=1, with natural Node
  shutdown: 12/12 plus 40/40 expected status and error (<1s per invocation).
  This is promising but not proof all environments fixed. No product
  change yet.
- Keep native stdout/error behavior and Wasm host data cleanup, use actual
  error output and nonzero status; do not pretend threshold passes by
  killing the child and declaring success. Never suppress security traps.

Proposed coherent maintenance release .71: fix Node CLI error handling in
`targets/wasm/run.mjs`, catch errors including missing/malformed file and
instantiation, keep successful return status and stdout unchanged, natural
shutdown (not process.exit). Synchronous stderr only as needed, avoid
logging unbounded user-provided data, preserve trap code/message, avoid
uncaught exception footer if not needed. Test exact old stress binary
default engine 100 consecutive fresh processes, native/Wasm result
parity, full unchanged default List suite(s), successful outputs and
different traps, malformed file and forbidden imports. Real Chrome/WebKit
regression remains mandatory; this is Node CLI adapter not browser host.
If natural catch intermittently hangs, capture before/after error output,
do not hide; inspect Node shutdown, safe cleanup and bounded worker tools.
Propose separately improving async I/O after the real defect is addressed.
Keep .69/.70 historical evidence unchanged; final production readiness still
requires physical platforms, independent audit and unchanged 72h soak.

## Stage outcome
100/100 actual default-Node processes terminated with correct status1, expected prior stdout and exact capacity error; identical stress Wasm SHA 0d7f62cc6fc653973599201611c3d0a64eb460d79b7314c7d9fdd889f6d8567d. Mean 0.2031s, maximum 0.5481s, 6 other CLI outcome checks. Default List102, typed List67, Text68, Wasm differential36 passed. No forced exit, no engine flags, no skipped security trap. This is evidence for this host/version, not proof across all runtimes.
