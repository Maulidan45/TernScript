# TernScript

**One Language. Every Layer.**

TernScript 1.0.0 is a statically typed, semicolon-free programming language
that targets native machine code and WebAssembly. The project is designed
for concise syntax, lightweight builds and explicit capabilities.

## Quick start

Use the official verified platform installer once (Windows x64 or Debian /
Ubuntu Linux x86-64 with LLVM 19 available). The first setup can download
pinned development tools. After setup, reopen your terminal:

```sh
ternscript new myweb --template fullstack
cd myweb
ternscript dev .
```

This starts a local-only reference application with a native backend, Wasm
frontend, typed contracts and SQLite persistence. Use the verified supported
deployment adapters for Docker, Vercel Preview and Railway-style containers;
the development server is not a public production gateway.

```
fn add(a, b) = a + b
print(add(2, 3))
```

The updated setup offers automatic installation of the bundled TernScript editor extension (official bird icon, syntax highlighting and local compiler LSP) in detected compatible editors. See [editor integration](docs/editor-integration.md) for setup options and verification scope.

Read [the language specification](LANGUAGE_SPEC.md), [architecture](ARCHITECTURE.md),
[release and installer scope](docs/release-1.0.0-scope.md),
[security policy](SECURITY.md) and [contribution guide](CONTRIBUTING.md).

## Build from source

Rust 1.89.0, compatible LLVM 19 libraries, a C linker and (for Wasm)
a compatible Wasm linker are required. Cargo dependencies are vendored.
Follow the platform-specific requirements in the release scope.

```sh
cargo build --release --locked --offline --workspace
cargo test --workspace --locked --offline
```

Local tests can be run without GitHub Actions. Historical binary previews,
internal CI configuration and raw private QA transcripts are not part of
this source snapshot. Generate release binaries separately; do not treat a
historical benchmark or an unsigned build as a new security certification.

## Verified scope and limitations

The internal review covered local native Linux and Windows development,
bounded HTTP/TLS and SQLite fixtures, selected database integrations, and a
one-hour Linux benchmark with 32 concurrent clients. It is not a claim of
millions of simultaneous users, all-platform compatibility, all-feature
production readiness or independent security certification. Read the
security policy before exposing an application to untrusted inputs.

Report ordinary reproducible bugs using GitHub Issues. Never post
credentials, customers' data, private config or exploitable details publicly.

License: Apache-2.0. Third-party dependencies retain their own licenses.
