# Browser authoring preview — feasibility stage for alpha.58
29 Dec 18:45 WIB. Separate from alpha.57 source during the ongoing Linux
regression; compiler copy identical except excluding the LLVM host binding
on wasm32. Do not modify/pack alpha.57 source until regression complete.
- Official Rust 1.85.1 wasm32-unknown-unknown target installed.
- Actual compiler lexer/parser/semantic analysis compiled to Wasm, plus
  a bounded standalone scalar evaluator (not native compilation).
  Source/output 16KiB, 2048 expression nodes, 50,000 fuel, depth64, max
  memory 32MiB, no native capabilities/imports, no external service.
- 6 Rust unit tests, Clippy -D warnings, 87 actual sandboxed Chrome checks
  offline file/worker, desktop/mobile viewport, source export, Unicode,
  literal markup, fuel, call depth, integer overflow, assert, unsupported
  effects, source/output limits, no network request and no JS error.
  Initial Playwright string wait was correctly blocked by CSP; changed
  test to element-enabled assertion, never relaxed page CSP. UI example
  change now clears stale output, edits cancel active worker. Real
  iOS/Android/Safari device tests still required.
- Wasm 505,763 B SHA256 ddc3474b6c3ddec1b721e4e651edbbd5e81b1f7a2a4eaa336657a55a6852e6c9.
  Single HTML 683,505 B SHA256 6b186856c89e9c6391bafca985e920163939ebf05b1b2f55e66f8ea8ba6925c8.
  Offline ZIP plus licenses 241,552 B SHA256 457e5ded5352952ea94ed6d3eb96ef555a3e96e5d7aca32018cfcc23c1283a8c.
- Preserve user workflow: browser can edit/check/run scalar examples
  and export .tern. This is not full native mobile compiler nor support
  for standard-library imports, DB, frontend app building, or Apple
  signing. Actual Safari/device testing and full native Windows runtime
  remain distinct gates.
- On alpha.57 checkpoint completion, integrate browser crate into main
  workspace (copy browser sources/tests only; same compiler source, gate
  host LLVM on wasm32), update lock/version, rebuild Wasm + reverify
  actual desktop/mobile viewport tests; add documented browser package
  and CI. Do not claim stable 1.0.
- Float print uses Rust's round-trip display, native may differ in
  formatting; preview documentation distinguishes that.

- Browser preview sent to Dana 18:46 WIB, Library libfile_e5a43d9e05bc819195b72bc32c7367bf.
- WebKit Linux 26.5 was installed through official Playwright package
  mirror, plus verified isolated Debian GTK4/Graphene/cairo/LZO packages
  from signed trixie index. First actual WebKit run completed all early
  desktop examples, but final repeated worker startup exceeded the 5s
  safety cap. Updated preview reuses idle isolated Worker and cached
  Wasm instance; terminates on cancellation, fatal trap, timeout and
  pagehide. No CSP, memory, fuel or time limit relaxation. Chrome and
  WebKit reruns in session 8725. New HTML SHA
  706a3fe104b09244d51898d96ff2594a5262c9c8d099c9c25ebd30d804db8939
  (older delivered preview remains valid Chrome-tested artifact).
  Actual WebKit Linux test is not native Safari/iOS device evidence.
- New reproducible build_offline.py pins Wasm max memory, no imports,
  stack size; Wasm initial linear memory 2,162,688 B and maximum
  33,554,432 B. These are module memory bounds, not total browser RAM.
- Persistent Worker update passed both actual Chrome (87 checks) and
  actual WebKit Linux 26.5 (87 checks), desktop & mobile viewport, file
  offline, no HTTP(S) requests, save/source export and failure limits.
  Original WebKit late-worker timeout fixed by reuse, no bounds relaxed.
  Actual Safari/iOS/Android devices still unverified. Logs
  /tmp/tern-browser-probe-chrome-reuse.log and webkit-reuse.log.

- Updated WebKit-tested preview ZIP 241788 B sent to Dana; Library libfile_31370a3177f88191b63fc067e9860760.
