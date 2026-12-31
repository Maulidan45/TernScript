# Actual Windows frontend check (29 Dec 2026, 19:11 WIB)
Dana ran the previously distributed TernScript alpha.57 Windows x64
core preview in real Windows PowerShell (7.7.1) without WSL and supplied
a screenshot. Observed three successful commands:
- `.\ternscript.exe --version`: `ternscript 0.1.0-alpha.57`
- `.\ternscript.exe check .\examples\hello.tern`: `Check passed`
- `.\ternscript.exe check .\examples\calculator.tern`: `Check passed`

Verified real native Windows executable startup and language frontend
checking on actual user hardware. No proof yet of Windows-hosted LLVM
codegen/linking, emitted .exe execution, private workspace ACL/build
behavior, Windows Text/List/JSON memory runtime or full platform parity.
Next: actual Windows build + execution with pinned LLVM-mingw, then
negative checks, memory runtime, Wasm/other platform tests. Screenshot
was provided privately; no account name or personal paths embedded.

## Actual native build and execution — 2026-12-29 19:37 WIB
User-supplied screenshot shows native PowerShell 7.7.1, TernScript
0.1.0-alpha.57, LLVM-mingw clang 19.1.7 (x86_64-w64-windows-gnu),
version/check successes, native build of examples/hello.tern to hello.exe,
and direct execution yielding "Hello, World!". The clang target-triple
override emitted a warning, not a failed build. This is actual Windows
user evidence of core native code generation/link/execution without WSL,
not full Windows runtime parity, independently audited security or a
complete CI pass. Alpha.58 Text/List/JSON test requested next. No user
filesystem paths or private screenshot copied into distribution.

19:41 WIB follow-up screenshot: user remained in the alpha.57 directory
and tried alpha.58-only example paths. TERN-E0403 path-not-found was
consistent with the old preview contents, not a failed runtime test.
Resent alpha.58 preview and explicit PowerShell directory/version check.

19:43 WIB: alpha.58 startup and correct directory confirmed on user's
new PowerShell tab; build denied due to absent TERN_CLANG in new process.
No runtime execution occurred. Resent setting and exact two test commands.
