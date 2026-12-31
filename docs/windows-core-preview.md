TernScript 0.1.0-alpha.60 — Windows x64 CORE PREVIEW
====================================================
This is a cross-compiled Windows PE32+ developer preview, NOT a stable release
and not yet independently run at this version on actual Windows. Alpha.57
core build/run was verified on Windows using LLVM-mingw 19.1.7. Requires 64-bit Windows 10/11; no WSL.
No Rust, Python or LLVM is needed for version/check/IR.

1. Extract the ZIP into a local folder.
2. Open PowerShell in the extracted folder:
   .\ternscript.exe --version
   .\ternscript.exe check .\examples\hello.tern
   .\ternscript.exe ir .\examples\calculator.tern
3. Expected first two outputs: ternscript 0.1.0-alpha.60 and Check passed.
   Do not disable endpoint security if unsigned preview is blocked.
4. Optional test script: tests/test_windows_core.ps1 -Compiler
   .\ternscript.exe -CheckOnly (run from a PowerShell session per your
   system's script execution policy). This script does not install anything.

For native BUILD/RUN, separate trusted LLVM-mingw 19.1.7 Windows MSVCRT x64
toolchain from:
https://github.com/mstorsjo/llvm-mingw/releases/download/20250114/llvm-mingw-20250114-msvcrt-x86_64.zip
151,654,593 bytes, SHA256:
f63f9657ec5642f456e1788d9083b530d0424dcad7a9a96d92208f2eb98cbf33
Verify archive with Get-FileHash -Algorithm SHA256 before extracting.
For example, after extracting to C:\llvm-mingw-20250114-msvcrt-x86_64:
   $env:TERN_CLANG = 'C:\llvm-mingw-20250114-msvcrt-x86_64\bin\clang.exe'
   .\ternscript.exe build .\examples\hello.tern -o .\hello.exe
   .\hello.exe
   .\ternscript.exe run .\examples\calculator.tern
A separate full LLVM 19.1.7 clang/wasm-ld is required for Wasm build;
LLVM-mingw does not include WebAssembly codegen. Set TERN_WASM_CLANG
and TERN_WASM_LD explicitly if a verified full toolchain is available.
Wasm emission on Windows is not yet verified.

Keep the fused libtern_win_core_windows_x86_64.a archive beside the compiler
(or explicitly set a trusted absolute TERN_WIN_CORE_LIB). Supports pure
Text/List/JSON, cooperative tasks, bounded process args and stdin with
explicit manifest and operator grants. Native HTTP, DB, filesystem and
UI/API effects are denied. The compiler refuses
overwriting existing outputs. Windows runtime ports and actual Windows
CI/execution remain required. It is not a claim of full platform parity.
See LICENSE and licenses/ for third-party notices.

Cross-link verification for alpha.60 isolated stage passed; integrated verification is underway. Actual Windows mixed Unicode console smoke passed. See the historical
windows-cross-alpha57.json and windows-memory-cross-alpha58.json for
prior proof. Cross-linking only verifies object/link format, not execution.
The actual Windows CI workflow and PowerShell integration script are
prepared but no full Windows CI run has been observed. Real alpha.57
user proof is documented in windows-actual-alpha57.md.
