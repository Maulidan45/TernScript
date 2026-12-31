# Progress log — 0.1.0-alpha.27
Date: 2026-12-29 WIB. Alpha.1–26 remain separate checkpoints.

## Implemented
- Native Linux std.fs.read_text literal ASCII basename -> unique affine Text. Root manifest filesystem_read exact grants and separate runtime operator allowlist/private absolute owner0700 directory. Anchored read-only no-follow openat traversal and regular owned0600 single-link descriptor, 64KiB/no NUL/UTF-8, bounded length and metadata recheck; empty accepted. Failure exit77 fixed diagnostic. No dynamic paths, write/list API or file handles.
- Transitive filesystem.read effect, context read_files and typed resource-IR op. No Wasm, async tasks, HTTP handlers or transaction callbacks; package cannot self-grant. Existing optional Text runtime links filesystem symbol into native single or combined runtime. No new vendored component.
- Actual file processing example with UTF-8 counts/search/replace/print, 1200 repeated reads and owner cleanup. LSP completion/diagnostics and correct distinction between Wasm-capable Text and native-only file input.
- Prior rate/fuel and one-command full-stack dev remain (docs/PROGRESS-alpha26.md).

## Stable-release blockers
Complete generic heap/lifetimes/MIR, native Windows/macOS/ARM and actual browser, richer standard library (CLI args/stdin, JSON, filesystem writes, time, etc.), rich UI/SSR, general async/public production network, per-user quotas/CPU isolation, remote DB/registry/signed releases, real remote CI/independent audit and representative 72-hour soak. Full 1.0 not ready.

## Verification alpha.27
- 161 Rust tests, Rustfmt/Clippy -D warnings and offline release PASS.
- 86 focused native file-input checks PASS: literal/runtime authority, Unicode/empty/exact64KiB, invalid size/encoding/NUL/missing grants, private modes and symlink/hardlink/FIFO/nonregular denial; 1200 scoped reads, independent owners and combined native DB linking; compiler target/async/HTTP/transaction/affine restrictions; both package source and archive self-grants denied and root-granted package actual execution; actual shipped file example output. LSP test identifies missing and valid grants, completion, valid Wasm Text and rejected mixed FS/Wasm. Initial LSP check used a compiler built before final LSP fix; rebuilt and verified successfully.
- Entire regression passed: 111 admission/fuel, 156 workers, 55 TLS, 95 auth, 62 transactions, 52 routes, 18 Text API and forged host, 31 Wasm Text and 1500 UI invocations, 49 DBText, 68 Text, 48 HTTPText, 22 nested wire, 56 nested, 15 numeric ABI, 101 store, 95 HTTP, 36 Wasm, 24 tasks, 5 language, 102 List+33 old forged+75 ergonomic+67 typed+21 typed forged+1500 actual List UI, actual Option<Int/Float/Bool> HTTP/Wasm, 51 unified dev, DB/full-stack/contract/package/LSP. VSIX, 86 unsigned SBOM components and distribution checksums. Bundled distribution independently passed all 86 focused file input checks.
- Compiler2156968B, file processing native executable354696B; Hello14376B p95 3.507ms vs C14376B p95 3.498ms, Wasm164B excludes host. Legacy unprotected HTTP microbenchmark 800/800, 8 local clients, 1514.94 req/s p95 10.701ms, API977400B; variable shared host results, no speedup or production performance claim.
