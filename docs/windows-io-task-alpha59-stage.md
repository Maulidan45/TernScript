# Windows IO and cooperative task runtime feasibility — next portability stage
29 Dec 19:15 WIB, separate source stage while alpha.58 Linux regression runs.
- Existing text process input port: keep original POSIX code on Linux.
  Windows args use operating-system wide argument vector via Rust
  args_os (no executable path, strict UTF-8, count agrees with C argc,
  64 args /16KiB each /64KiB total, TERN_ALLOW_ARGS=1). Bounded stdin
  unchanged with explicit TERN_ALLOW_STDIN=1. Filesystem remains excluded
  on Windows; native HTTP/DB, filesystem and UI/API denied by codegen.
  Existing cooperative task runtime source unchanged; Windows cross build.
- Windows Rust compact panic-abort Text/IO and Task cross Clippy and build
  pass, both native-static-libs only Windows system libraries:
  kernel32 advapi32 ntdll userenv ws2_32 dbghelp.
- Separate archives Text 5,340,316 B, Task 5,155,624 B. Pure IO/args/stdin/
  JSON parser examples cross-link at 358,400 B; async, channel and contextual
  tasks cross-link at 274,432–275,456 B. Mixed task+Text separate archives
  correctly revealed duplicate Rust std symbols. Do NOT relax linker.
- Added fused staticlib runtime/win_core referencing the same text and
  task sources, no code duplication. Cross Clippy/build pass, fused
  5,390,642 B (about 49% smaller than shipping both separate archives).
  Mixed actual task+Text compiled and cross-links 372,224 B. Seven sample
  PE32+ headers with DEP/ASLR/high entropy checked; file, HTTP/DB denied.
  Fused-only all-seven cross proof /tmp/tern-win-fused-all.log.
  No real Windows execution yet. Actual Windows test of std.args
  Unicode/quoted args, deny grants, stdin bounds, task deadlines and
  mixed behavior required.
- Next step when alpha.58 source checkpoint fixed: integrate staged
  Windows IO/task fused archive into main; native Windows compiler
  select a trusted sibling fused library or explicit operator env only,
  no two independent Rust archives, Windows compact panic-abort build.
  Preserve Linux runtime code and existing dispatch. Add actual Windows
  CI cases including env grants and deny tests, full Linux regression
  and measured package. No Windows filesystem/HTTP/DB parity claims.
- All seven sample programs also linked with the same fused archive only:
  PE32+ 372,224–373,760 B. The fused developer library saves about 49%
  archive storage versus separate Text/Task archives, at cost of somewhat
  larger individual task-only outputs. Use fused default for a single
  small trusted developer runtime; optional selective archives can be
  evaluated later. Report path in fused-only script corrected and both
  reports rerun to avoid overwritten evidence (session 47744).
- Final fused static unwind proof (test_fused_static_cross.py) all
  seven apps passed, 406,528–407,552 B, inspected imports Windows
  system DLLs only. Use -static-libgcc for generated executables
  to avoid dependency on LLVM toolchain libunwind.dll. No Windows
  execution claim. Report cross-out-fused-static/results.json.
