# TernScript 1.0.0: supported scope and installation

The 1.0.0 source is a scoped release build. Publish and use release packages only with matching exact artifact/checksum and test evidence. It is not a claim that the complete language roadmap, all platform/connector combinations, independent security review, power-loss qualification, or general internet-scale operation are certified.

## Developer experience

**Windows x64:** Use the verified native TernScript Setup executable. It installs a versioned, SHA-256-addressed compiler and runtime in the current user's LocalAppData, downloads the pinned official LLVM-mingw 19.1.7, WASI SDK 26 and Node.js 26.12.1 only when its trusted cache is missing, verifies archive SHA-256 and expected executable versions, registers a user-local native launcher, and adds only that launcher's directory to the user PATH. No administrator permission, Git, WSL, or Python required for ordinary development. Setup isolates the chosen PowerShell version's built-in module path and checks its security module before installation. Existing externally installed tools are reused only with the explicit `--reuse-configured-tools` option and version checks. Node.js discovery selects a single executable even when several installations are on PATH, and setup errors identify the missing or incompatible tool. The full first-time toolchain download is about 700 MiB if everything is absent; archives are discarded after extraction, and subsequent projects reuse the installed tools. Setup smoke-tests the new launcher before changing an existing installation; same-directory atomic publication uses explicit unique backup paths compatible with Windows PowerShell 5.1 and skips identical files. Windows code-signing/SmartScreen qualification is separate from artifact integrity.

**Linux x86-64:** The verified setup bundle offers one command for Debian/Ubuntu environments where LLVM 19 is available through the configured apt package manager. It checks native dependencies, installs missing system prerequisites with apt (sudo if required), uses an existing compatible Node.js or a pinned verified portable download, installs a versioned compiler/runtime with its trusted digest, and creates the user-local launcher. Cached-install integrity and launcher ownership checks use explicit failure paths and isolated Python; optimizer flags cannot disable them. No Git or Rust required for ordinary builds. Other Linux distributions must provide compatible system libraries and linker, and are not covered by the apt bootstrap.

Both setups verify a native Hello program, a Wasm Hello program and full-stack project creation before advertising success. These setup paths require native execution verification for the published package; a cross-build is not sufficient.

After the one-time setup, open a new terminal:

```sh
ternscript new myweb --template fullstack
cd myweb
ternscript dev .
```

The generated reference app uses a native backend, browser WebAssembly, typed contracts and a private local SQLite store. The dev server binds only to loopback and is not a public production HTTP/auth gateway.

## Included and qualified boundaries

- Native Linux x86-64 and Windows x64 compiler, checked language subset, WASM browser target and full-stack reference workflow. Physical Windows RC.1 snapshot repair evidence is recorded separately; final 1.0.0 builds must be checked again.
- SQLite private snapshots, explicit capability grants, bounded HTTP/TLS and individual supported operations for other database connectors. Check exact per-platform connector and deployment evidence. Windows/macOS/mobile/ARM and cloud database feature parity are not blanket claims.
- Local source-build adapters for Docker, Vercel and Railway; prior real Vercel preview evidence is historical. Vercel stateless hosting cannot persist a local SQLite file. Use a suitable durable database or hosting volume as documented.
- Fmt, lint, LSP and local package operations within the documented implemented subset. Public registry, general lifetime inference, all framework integrations, mobile, desktop and AI ecosystem modules remain roadmap work.
- Use release checksums and package manifests to verify trusted downloads. Dependencies are not automatically fetched per project. The installer does not disable antivirus or alter system-wide Windows PATH.

## Qualification limits

The one-hour local stress test requested for RC.1 is not the representative 72-hour soak, independent security audit, or certification for millions of simultaneous connections. Do not present local benchmarks as public-internet capacity guarantees. Keep unverified targets or new operations scoped as preview. The historical `dist/` binaries in source are not release packages; use only matching validated artifacts.
