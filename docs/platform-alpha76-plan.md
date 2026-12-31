# Alpha.76 gate 3: native toolchain and install evidence

Do not change alpha.75 source during its exact verification. Branch from the
verified alpha.75 commit. One alpha for this gate. No paid resources; don't use
Akalira model servers. Private main remains alpha.72 until the alpha.77 push.

## Acceptance matrix (fill with exact .76 digest and observed results)
Target | package/checksums | clean install/upgrade | version/doctor | compile and run native Hello | reference full-stack dev | browser authoring | environment
Linux x86_64 | pending | pending | pending | pending | pending | pending | real Linux
Windows x86_64 | pending | pending | pending | pending | unsupported until ported | separate browser capability | cross-build vs real Windows recorded separately
Linux ARM64 | pending | pending | pending | pending | pending if exact supported runtimes | separate browser capability | QEMU versus physical Linux recorded separately
macOS | pending/unsupported if no SDK/runner | | | | | | actual macOS required
iOS | native compiler not verified | not applicable to browser | | | | actual Safari separately | actual device vs WebKit
Other mobile | native compiler not verified | | | | | actual browser separately | actual device vs desktop emulation

## Implementation order
1. Inspect existing package_minimal.py, package_release.py, doctor, Windows CLI
   and native toolchain license/requirements. Reuse actual current manifests and
   checksums. Exact package should contain compiler, selected runtimes, host
   and relevant license/profile information, not Rust or optional dependencies
   that are unnecessary for application execution.
2. Design reversible user-local installation: no sudo/admin, system-wide PATH,
   forced overwrite, unsafe extraction or arbitrary download. Versioned new
   destination, verified SHA-256 manifest/trusted package, explicit compatible
   system toolchain and fail-closed preflight, upgrade using a separate
   version without losing user source/config; keep rollback possible.
3. Test installed artifact in clean isolated Linux fixture outside repo with
   controlled PATH (no Cargo/Node needed to run native apps), doctor/version,
   compile/run real Hello, shared host/contract and full-stack reference Todo;
   test denied corrupted archive, path traversal/symlink, collisions, missing
   toolchain and successful upgrade/independent old version. Measure disk size.
4. Windows package: native Windows without WSL, existing fused runtime, explicit
   pinned Windows LLVM-mingw 19.1.7 and separate Wasm toolchain as required;
   check current CLI capability before declaring support. Construct one concise
   exact-release native PowerShell smoke (no disabling endpoint protection,
   no system PATH modifications, no admin), package integrity, doctor/version,
   compile/run Hello, Unicode and Float, upgrade only if supported. Prefer
   trusted no-cost native runner if available without pushing to remote early.
   If actual physical Windows isn't accessible, report cross-build and offer
   Dana one short test after package ready; don't claim native installer pass.
5. AArch64 package and QEMU exact ELF compile/run, note not physical. macOS and
   iOS must have actual target-specific tools and run proof; desktop WebKit
   browser tests do not certify iPhone Safari or native iOS compilation.
6. Exact .76 source, dist, installation profile regression, audit, Git bundle,
   archives and evidence. Explicitly label missing platforms; no stable
   production claim. Do not stall independent work while awaiting optional
   physical smoke when scoped initial Linux target can advance honestly.
7. Alpha.77 uses the same exact alpha.75/76 native embedded Todo app and local
   TernDB supported profile for representative load, acknowledged row
   correctness, CPU/RSS/disk, latency/admission, controlled restarts,
   backup/restore and rollback. Do not create a separate synthetic demo for
   the workload; freeze and official continuous 72h only at alpha.79.
