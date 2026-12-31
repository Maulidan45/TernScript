# Alpha.60 Windows Unicode correction (isolated preview stage)
At 19:48 WIB user confirmed alpha.58 native Windows List exact, JSON exact,
Text counts exact, but Unicode console mojibake persists after chcp 65001.
User explicitly requested no weird characters. Do NOT claim fix until
actual Windows retest. Stage from the current alpha.59 source, version .60.
- Windows scalar String uses trusted compiler-embedded windows_console.c
  with GetConsoleMode, MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS),
  WriteConsoleW, bounded 4096 byte chunks with UTF8 boundaries, partial
  writes, and ordinary byte UTF8 fwrite on redirected stream. No code page
  mutation. Numeric C output flushed before direct console output.
- Windows dynamic Text uses Rust std stdout UTF-8/UTF16 console path,
  flushes C stream first and checks writes/flush; Linux existing printf
  unchanged. Windows generated IR target triple explicitly matches clang,
  avoids misleading target-triple override warning. Temporary console.c
  fixed-name cleanup. No new external package.
- Strict C cross compile -Wall -Wextra -Werror: COFF object 2165 B.
  Host simulated WinAPI harness (19 checks) exact Unicode, UTF8 boundary,
  partial output, redirect and error behavior. Not actual Windows.
- New examples/windows_unicode/main.tern scalar/interpolated/dynamic/JSON
  mixed Unicode expected exact lines verified by existing Linux compiler.
- Windows Clippy passed. session 30573 building Windows CLI, fused runtime,
  new Linux Windows-IR emitter; targeted ABI test session98138. Wait/poll.
- Need cross-link using new windows_console.c for every generated Windows
  program; test PE imports and size, verify no triple warning for native
  IR, mixed Windows fixture. New PowerShell actual test captures strict
  UTF8 redirected output; also ask Dana to run sample in real console.
  Generate lightweight .60 isolated Windows preview with docs and
  exact new archive; deliver only after cross proof, not full release.
- After main .59 source checkpoint, integrate changes into main .60 and
  rerun all full source/post, preserve Linux binary semantics and UI.
- 19:56 WIB stage build completed: Windows cross Clippy, release CLI,
  fused compact archive and targeted ABI test passed. 22 actual Windows
  PE cross-linked, min 11,776 / max 411,648 B, all expected system DLLs
  only; new scalar fixture imports WriteConsoleW and MultiByteToWideChar;
  no override warning with -Werror=override-module. 4 unported denied.
- Verified preview archive 2,824,441 B SHA256
  77d1607e4f7a834d08212b5261c1e63865ddb5a5f379b27f21a3ef4dd36cdac4,
  214 files, all contents byte verified; README path literals checked
  no unexpected controls. Library libfile_fd757ff7d82c8191bab938dceadc9ca6.
  Sent user native preview and exact cd/env/test commands 19:56.
  Actual console retest pending.
- 20:01 WIB user screenshot confirms actual alpha.60 native Windows
  text and mixed Unicode samples correct, no previous mojibake or
  target-triple warning. Real displayed Unicode fix verified; full
  byte-exact redirected output and IO/task test suite requested.
