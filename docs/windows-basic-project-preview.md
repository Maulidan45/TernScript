# Windows basic project starter preview (post-alpha.62 development)

Windows-native `ternscript new NAME [--template basic]` and `ternscript
init [.|NAME]` create the same inert `main.tern` and `ternscript.toml` as
Linux. The command itself does not require LLVM, WSL, Python, Node, admin,
network, or application execution. The compiler's `check` needs no toolchain.
Native `build`/`run` still require LLVM and suitable runtime profiles.
Full-stack starter and native dev server remain Linux-only.

Windows preview accepts only an exact ASCII identifier child or explicit
current directory for init. Drive-relative, UNC and alternate data stream
paths, DOS device names, ambiguous names and path traversal are denied.
The operator's current directory is trusted; its canonical local-drive
ancestors are held open without FILE_SHARE_DELETE and checked for reparse
points. A child is never canonicalized to adopt an arbitrary junction target.
Fresh output uses CREATE_NEW/exclusive sharing, preflighting both expected
files; no existing file is truncated. A partial scaffold on unexpected I/O
failure remains for inspection. This is not a sandbox against an adversary
with full control of the same account or the filesystem/mount.

Evidence: native Linux shared grammar/payload unit tests (2), Linux full CLI
regression (130 Rust tests, 100 scaffold checks, 49 signed package operations)
and Windows x86-64 cross-Clippy/release PE build passed. Actual Windows
new/init and NTFS behavior are NOT yet verified; `tests/test_windows_basic_project.ps1`
is the disposable real-hardware smoke including no-overwrite and junction denial.
