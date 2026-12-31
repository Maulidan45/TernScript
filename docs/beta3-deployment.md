# Beta.3 native install and portable deployments (candidate)

Beta.2 main `0ea84c0fc125ece5eb0a7e72edc2888983856af2` passed its actual Linux
and Windows x64 database gates. Beta.3 retains those database regressions and
adds easier Windows installation and source deployments. The first beta.3
candidate has not yet passed its full exact release matrix.

## Windows (no WSL, no administrator)

Install either verified Windows archive using the existing private versioned
installer. After obtaining and SHA-256 verifying the pinned LLVM-mingw
19.1.7 package, extract it to a trusted absolute path. Run the installed
`activate-windows.ps1 -LlvmRoot C:\path\to\llvm-mingw` in PowerShell 7.
Only the current process PATH and TERN_CLANG change. A separate full LLVM
19.1.7 root may be provided with `-WasmLlvmRoot` for Wasm. No automatic system
changes or downloads. The native compiler still verifies tool versions.
Close the shell to discard activation. Compiled applications do not require LLVM.

## Source import (Windows, Linux or macOS)

Use the verified starter ZIP, extract, edit `app`, commit to a private repo
and import on the chosen platform. No compiler installation on the workstation.
For packaging from this source tree, use:

    python3 scripts/package_deploy_starter.py --toolchain VERIFIED_LINUX_ZIP --sha256 TRUSTED_COMPLETE_SHA256 --target vercel --example preview --output NEW.zip

Select `railway` or `docker` for a private persistent SQLite notes app; Vercel
stateless notes export is denied. Use `--example firestore` for read-only cloud
connector with restricted test credentials; no external connection is made by
packaging. Each build verifies the selected package SHA-256 and internal exact
manifest before compiling native Linux/Wasm. The image runtime excludes LLVM.
The three supported archive closure preserves notices, but does not add
arbitrary database effects or platform-level authentication. Do not commit
credentials or claim this is an official platform runtime.

Local beta.2 baseline probe of this new packager produced 10,901,428-byte
Vercel starter instead of embedding the full 25,269,101-byte toolchain. Actual
native/Wasm compilation passed on all three targets using selected archives;
14 negative packaging checks passed. Fresh beta.3 artifacts and container
runtime tests remain necessary. Do not imply a real macOS/iOS compiler or
physical ARM qualification from portable source packaging or desktop WebKit.
