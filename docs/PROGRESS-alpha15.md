# Progress log — 0.1.0-alpha.15
Date: 2026-12-29 WIB. Alpha.1–14 remain separate checkpoints.

## Implemented in alpha.15
- Dedicated Wasm Text API get_text/post_text with literal root-granted alias, exact JSON string response, POST exact {text:string}, synchronous callback fn(Int,Text)->Unit. Named live Text/loan source borrowed non-consumingly; scalar ID evaluated first and ownership checked. Host copies immutable string synchronously before promise dispatch, encoded body max16KiB, response64KiB. No owner/address retained across await. Ordinary numeric wire stays unchanged; numeric-only metadata v2, mixed v3 distinguishes Text/words and verifies exact grant/zero words for Text.
- On completion the host validates response UTF-8/NUL/size, scoped active site+token can be taken once inside invocation to create unique Text owner. Compiler callback consumes it, generated cleanup releases it. Error/cancel/timeout deliver status and empty Text; late replies ignored. Wrong transport, forged token/site, reused/unconsumed completion fail closed. Existing numeric callbacks preserve compatibility.
- Full-stack persistent notes UI: actual compiled Wasm text input -> checked Text API -> fixed loopback same-origin Node proxy -> native typed HTTP Text -> prepared SQLite -> returned Text displayed literally, then separate GET native process reopens store and loads note after restart. Tested real Unicode, HTML and SQL injection strings as data, copied request after scope drop, duplicate, size, wrong grants, malformed response, cancellation/late reply/timeout/disposal; mixed numeric and Text callbacks in same compiled Wasm. Local development reference, no public deployment or actual browser GUI claim. Sequential write/read mode due single listener/store writer architecture.

## Prior capabilities
See docs/PROGRESS-alpha14.md and earlier snapshots: LLVM native/Wasm nested copyable types, affine native/Wasm Text and DOM, native HTTP/DB Text, strict typed numeric client transport, bounded HTTP/SQLite/migrations, bounded native tasks, local packages/formatter/lint/LSP/VSIX, source ZIP/restore scripts.

## Still incomplete toward 1.0
- Heap collection/affine aggregate lifetimes, general nullable owned payloads, whole-program MIR/optimizer, native Windows/macOS/ARM.
- Multi-route/method servers, transactions and multiwriter/remote DB, generalized async I/O, streaming/TLS/HTTP2/WS, auth/observability.
- Richer TernUI forms/router/components/SSR/hydration, actual browser GUI certification.
- Remote registry, transitive solver, complete IDE, signed multiplatform releases, independent security audit and representative 72-hour soak. Full 1.0 not ready.

## Verified alpha.15
151 Rust; 18 dedicated API checks plus real full-stack persisted Text form roundtrip and crafted invalid token/transport proof; 31 Wasm Text checks+1500 event updates,49 DB Text,68 native Text,48 HTTP Text and all prior regression tests pass. Fmt, Clippy, offline release, typed contracts, LSP, package, standalone demos and dist checksums verified. Next: bounded static multi-route/method table to serve GET/POST notes on one listener/process, then general backend hardening.
