# Progress log — 0.1.0-alpha.33
Date: 2026-12-29 WIB. Alpha.1–32 remain separate checkpoints.

## Implemented
- Explicit `build --managed` native/Wasm outputs, target/profile-specific names, safe source stem, no `-o` combination. Compiler allocates private project-local .tern-build only after successful compilation/linking.
- Linux owner0700 directory, single-link regular files owner0700 native/0600 Wasm and index, O_NOFOLLOW/nonblocking final opens and already-open directory anchoring through /proc/self/fd. Nonblocking cooperative exclusive flock. Strict duplicate-rejecting deterministic format-1 index (64KiB, max128 entries; each artifact max64MiB), length/mode/SHA256 and exact directory membership validated before mutations, no-clobber new output and rechecked atomic replacement.
- `clean [PROJECT] [--dry-run]` verifies all entries first, rechecks before each unlink, only removes verified unchanged managed names and index/empty directory. Unmanaged outputs, source, manifest, lock and unrelated files never recursively deleted. Tamper/unknown/symlink/hardlink/malformed/partial state denied, manually inspect incomplete transactions. Not signed provenance or protection against malicious same-UID modification.
- Previous full stack/compiler/runtime/CLI/Chrome functionality remains (see earlier progress logs).

## Stable-release blockers
Generalized type system/heap/lifetimes/MIR, richer standard library, native Windows/macOS/ARM and broader browser/interactive/mobile coverage, advanced frontend/SSR, general async/public service networking/multiuser authorization/quotas/CPU isolation, remote DB/registry/signed releases, actual remote CI/independent vulnerability/security audit and representative 72-hour soak. Full 1.0 not ready.

## Verification alpha.33
- Rustfmt/Clippy -D warnings,165 Rust tests and pinned offline release PASS.
- 197 focused actual managed-build checks PASS: six profile/target artifacts, exact modes/digests/sorted index, repeated identical and changed source rebuild, executable output and Wasm magic, dry-run/clean preserves normal outputs/source/manifest/lock, failed compile/invalid flags/invalid stems, extra file/directory/link, modified bytes/mode, symlink/hardlink/FIFO, malformed/duplicate/traversal/oversized index, absent index, unsafe directory mode, cooperative lock and no-follow refusal. 
- All prior full regression suites PASS on first run, including 117 developer CLI,99 Todo,464 native/Wasm JSON,27 forged JSON ABI,150 native JSON,111 CLI IO,86 FS,111 admission/fuel,156 workers,55 TLS,95 auth,62 transactions,52 routes,18 Text API,31 Wasm Text+1500 UI,49 DBText,68 Text,48 HTTPText,22 nested wire,56 nested,15 numeric ABI,101 store,95 HTTP,36 Wasm,24 tasks,5 language,102 List+33 forged+75 ergonomics+67 typed+21 forged+1500 UI, typed List Option API,51 unified dev, DB/full-stack/contract/packages/LSP. Dist independently passed 197 managed checks and 45 actual sandboxed Chrome Todo assertions. 87 unsigned SBOM Cargo components; VSIX and dist SHA256 checks passed.
- Measured local benchmark: 256/256 checked requests,16 clients/4 transport workers,938.97 req/s p95 19.167ms, zero errors and exact cap drain. Legacy loopback800/800 1462.67 req/s p95 10.995ms. Compiler2349480B, Hello14376B p95 2.161ms vs C14376B p95 1.696ms, Wasm164B. No general comparative performance claim; host variability.
