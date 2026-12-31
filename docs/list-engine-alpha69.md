# Node Wasm stress timing investigation (alpha.69)

During the exact alpha.69 regression on Node 24.24.0, the existing large List
reserved-capacity pop-then-push trap test intermittently exceeded its 45-second
deadline. Three full runs stopped at that case, including one after ARM builds
finished. It is **not a newly changed Wasm binary**: the identical alpha.68
and alpha.69 source yields byte-identical LLVM IR and Wasm:
- IR SHA256 `f6af26bf33165662f9f9b46ba75248515f8517e23a3e774b86905d5199ba1ea4`
- Wasm SHA256 `0d7f62cc6fc653973599201611c3d0a64eb460d79b7314c7d9fdd889f6d8567d`

Both default Node executions did return the expected TERN-R0502 capacity
trap in isolated attempts (0.395s new, 0.221s old); a repeated focused
alpha.68 default-Node run also exceeded 45 seconds on identical Wasm. On
the same binary the baseline-only compiler flag `--liftoff-only` gave three
consecutive expected traps; optimizer-only `--no-liftoff` had two 8-second
timeouts and one expected trap. Disabling Wasm tier-up alone also had a
timeout. This is evidence of an engine-mode-sensitive intermittent hang,
not proof of the underlying V8 cause.

A subsequent ten-attempt baseline-only repetition also timed out on its
first attempt (8-second diagnostic limit). Thus baseline-only mode is not
a proven solution and engine mode is not a sufficient root-cause diagnosis.

The targeted test supports an **opt-in diagnostic**
`TERN_LIST_STRESS_BASELINE=1` for that one case; default CI is unchanged.
One full List suite with the exact case on Liftoff-only passed all 102
native and Wasm checks. The program, resource quota, expected error, native
execution and 45-second deadline were unchanged; all other cases used
default Node settings. No production runtime code was changed, and no test
was skipped. The intermittent stress behavior is unresolved, including in
the old version; it must be investigated before claiming production
readiness. See preserved focused, engine-diagnostic and failure logs.
