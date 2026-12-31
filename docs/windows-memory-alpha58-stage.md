# Windows native memory runtime feasibility — staged for alpha.58
29 Dec 19:00 WIB. Independent proof outside current alpha.57 repo.
- Copied runtime/text & runtime/json only, exact existing code except
  Windows cfg denies unported file/IO (exclude fs_read and io_input) and
  Windows JSON pointer bounded scan preserves MAX_PATH+1 before CStr.
  Linux runtime code unchanged. Compiler staged entry
  generate_windows_memory permits Text/List/JSON and denies native HTTP,
  DB, filesystem, process args, stdin, tasks, UI/API.
- Rust 1.85.1 Windows GNU target; locked vendor build, Clippy
  --all-targets -D warnings passed. Compact panic=abort Windows staticlib
  successfully cross-built: 5,282,858 B, native dependencies reported
  -lkernel32 -ladvapi32 -lntdll -luserenv -lws2_32 -ldbghelp.
  No extra GCC runtime dependency needed in LLVM-mingw link proof.
- Five actual Text, List<Int>, List<Float/Bool>, affine Text language and
  pure in-memory JSON programs compiled and linked with LLVM-mingw
  19.1.7: all PE32+ x64 347,136–347,648 B, DEP/ASLR/high entropy verified.
  Five deny cases verified TERN-E0601 (stdin JSON parser, fs, process args,
  scoped HTTP/DB, tasks). Earlier JSON parser was correctly denied due
  stdin; replaced proof with pure memory fixture, no restriction relaxed.
  Results cross-out/results.json, script test_memory_cross.py.
- Actual Windows execution of these binaries still pending, never claim
  verified Windows runtime. User got alpha57 Windows core preview and
  instructions; do not force extra toolchain download without need.
- After alpha57 source checkpoint package, integrate stage into alpha58
  alongside portable offline browser. Copy only changed text sources
  into main, add Windows memory capability to codegen generate_windows
  and Windows CLI guard (still deny HTTP/DB/task/fs/io/UI/API native).
  Build staticlib with Windows-only CARGO_PROFILE_COMPACT_PANIC=abort;
  leave Linux regular/compact unchanged. At link for native sem.text,
  sem.list or sem.json_query, select explicit trusted TERN_TEXT_LIB_WIN
  or sibling libtern_text_windows_x86_64.a; pass reported six Windows
  system libs only. Re-check Windows Clippy/build, new native PE proofs,
  Linux Text/List/JSON regression, Windows CI case set + README.
  Do not weaken root/private file/IO permissions or claim platform parity.
