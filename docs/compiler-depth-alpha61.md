# Compiler stack-depth and deterministic corpus hardening

29 December 2026. A new structured test on the ordinary debug Rust test
thread reproduced a stack overflow at semantic analysis of an expression
with a 31-operator chain. Separately, nested arithmetic chains amplified
structural expression depth beyond the parser's syntactic recursion limit,
and 40 nested synchronous calls also exhausted the original debug semantic
stack. After semantic splitting alone, native codegen still overflowed on
62 nested binary nodes. These were development-process failures, not proof
of a browser or production vulnerability; release .60 CLI and bounded
browser accepted some of the deep sample expressions when tested.

The parser tracks constructed expression depth by ID (including reuse for
qualified calls) independently of syntax recursion. The explicit maximum
is 96 nodes from root to leaf; excess input returns TERN-E0101. Existing
48 parser-depth and 32 chain limits remain. Ordinary valid inputs and
three separately nested 31-operator arithmetic chains still lower. More
complex expressions can be split into named intermediates. This is a
compiler resource limit, not a limit on the number of lines in an app.

Semantic analysis and codegen now dispatch call families into separate
non-inlined helpers. Ordinary scalar recursion no longer reserves every
intrinsic's debug frame, and nested ordinary calls no longer reserve the
whole call dispatcher frame. Guard order, checks, evaluation order and
actual generated language operations are retained. No new runtime dependency.

Verified in ordinary debug tests: 12,000 reproducible structured mutations
of eight local seeds, 1,456 parsed, 1,176 typed, 2,352 successful target IR
outputs (two targets, each byte-compared on repeat). Three structured tests
passed, including extreme depth rejection, valid 93-operator chains,
40 nested calls and 40 nested conditional blocks. Compiler Clippy and
all compiler tests also passed. This is deterministic mutation testing,
not a claim of exhaustive fuzzing or independent security certification.
Release comparison on candidate before version bump: 168 target checks,
111 byte-identical IR outputs, 57 byte-identical expected rejections. Actual
persistent Wasm browser frontend: 18 depth/recovery checks, and actual
native CLI safe rejection + executable recovery passed. Compiler executable
2,537,968 bytes vs 2,472,432 (increase 65,536 bytes); generated IR unchanged
for accepted corpus. Offline HTML 691,654 bytes vs 684,058. No new runtime
dependency.
