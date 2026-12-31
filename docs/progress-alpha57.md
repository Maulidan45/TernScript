# Progress — 0.1.0-alpha.57 (development)
Date: 2026-12-29 WIB. Verified Alpha.56 remains the delivered checkpoint.

## Native Windows without WSL
- Separate Windows x64 CLI entry; Linux CLI remains intact. Core frontend
  reuses same lexer/parser, module/lock validation, type/ownership checker,
  effect manifest, codegen and LSP. No Windows support claim for unported
  native HTTP, database, dynamic Text/List, file/IO or task runtime.
- Windows-native LLVM IR has correct bounded diagnostic `_write` CRT ABI
  (i32 return and length) instead of POSIX `write` i64. Windows core
  supports check/ast/symbols/context/ir, build/run with external pinned
  LLVM-mingw 19.1.7, read-only fmt and LSP. Wasm check/IR supported;
  Wasm build requires separate full LLVM 19.1.7 clang and wasm-ld,
  not the stripped LLVM-mingw package.
- Windows-only private temp DACL with exact process user SID, protected
  owner/ACE checks, reparse denial, directory handle held against rename,
  fixed child cleanup and delete-by-handle. Output is new-file-only,
  exclusive handle, rejects devices/ADS/ambiguous paths; existing files
  are not replaced. Actual Windows ACL tests still required.
- Verified official Rust 1.85.1 Windows GNU target, Debian signed-index
  MinGW toolchain packages, LLVM-mingw 19.1.7 release toolchain.
  Native Windows Rust cross build and Clippy succeeded. Initial
  compiler produced PE32+ x86-64 executable 1,933,824 bytes
  with Windows DLL imports, no Linux shared dependency. Cross-link
  status only, not verified Windows execution.
- Prepared actual Windows CI with pinned toolchain, PowerShell integration
  tests and ACL unit tests. No remote CI run yet. Linux regression
  and final cross-link tests completed.

Remaining: actual Windows execution with no WSL; broader Windows runtime
features and Linux ARM64/macOS, Android/iOS authoring and deployment paths.
The production 1.0 gates in docs/release-gates.md remain mandatory.
- Final Windows core cross build succeeded with explicit separate Wasm
  toolchain configuration, PE32+ executable 1,934,336 B; Windows and Linux
  Clippy pass. Isolated verified Debian Wine 10 loader aborts during its
  own prefix initialization (`free(): invalid pointer`) before launching
  TernScript. This is not a TernScript test result, no ACL relaxation.
  Actual Windows PowerShell/CI validation remains necessary.
- Windows core preview ZIP (1,321,346 bytes, 192 members, SHA256
  8d317600269dfbb8343579da3a17f5a6403a5db11301b43fccbdf42bc89f4a3e)
  was created, verified byte-for-byte and delivered to Dana at 18:34 WIB.
  Library libfile_35267c3d50848191aa570f4b8e24847d. Asked Dana for actual
  Windows version/check proof. Do not redeliver unless requested.
- Linux first unit run failed only the new unsupported-runtime test's
  harness: direct parsing didn't resolve std.http import. The test now
  loads an actual scoped_users program through modules::load; identical
  intended assertion TERN-E0601. Workspace test rerun in session 89804
  (/tmp/tern-alpha57-linux-test-rerun.log). Main build/cross test session
  99907 continues independently; check results. No semantic/runtime
  restrictions changed.

- Corrected Linux workspace rerun: 178 tests passed, zero failures.
- Official LLVM-mingw 19.1.7 cross-link verification on Linux passed
  all eight actual TernScript examples (Hello, calculator, control,
  modules, arithmetic, nested, scalar ownership, and variants).
  Resulting Windows PE32+ executables 11,776–12,800 bytes, x86-64 machine
  type, ASLR+DEP+high-entropy flags verified. No Windows execution claim.
  Report was generated in the separate cross fixture; local source
  regression started in session 72257 at 18:38 WIB, with final post
  dist check queued. User-facing preview already delivered.
- Alpha.56 source repack .tar.xz verified 21,997,952 bytes, 75.18%
  savings, exact 6,396 files and restored CLI version/checksums.
  User received the compressed source link (Library
  libfile_2e9bd336dd8081918d38cc8b428aba9e).
- Full broad alpha.57 regular Linux source regression completed
  including all prior DB/HTTP/security/native-Wasm/Chrome/CLI suites,
  actual private TMPDIR tests, 178 Rust tests, Clippy, and VSIX/SBOM.
  Final dist regression and selective package checks completed.
- Final dist regression and seven isolated selective deployment/developer
  profiles passed (no Rust/Cargo on PATH); PG97/Maria191/Mongo195/
  Firestore228/API74/cloud111/nested46/host93/components65/hydration222+33/
  scoped196/context84/temp41/actual mixed Chrome25. Linux compiler remains
  2,509,296 B; base native Hello 14,376 B and prior tracked executables
  unchanged. Core ZIP 1,536,897 B. Windows cross-built preview and eight
  sample executables included with explicit cross-only status.
