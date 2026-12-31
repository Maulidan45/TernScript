# Progress log — 0.1.0-alpha.9
Date: 2026-12-29 WIB. Alpha.1–8 remain separate verified checkpoints.

## Implemented and verified in alpha.9
- std.api.get/post/cancel with static logical alias, root manifest contract file/endpoint grant, exact compiler verified method/path/request and response schema, named synchronous typed completion callback. POST scalar record and scalar/record Int Float Bool responses. CLI/context/LSP integrate binding; no arbitrary URL, strings/nested payloads or JS eval; effects propagate network.contract; native target/async misuse denied. Up to 64 call sites/16 named grants, 64KiB embedded metadata.
- Real Wasm lowering copies typed numeric request words synchronously via bounded memory pointer/count. Host checks operator-supplied same-origin route/schema against embedded metadata, independently grants exact aliases, snapshots contract, reuses bounded schema-validating client, handles pending max eight/one per alias, deadline 5s, cancellation and disposal. Typed completion trampoline reconstructs record/scalars from checked per-callback token; no user-language raw pointers, stale results ignored. Callback status and zero failure payload documented; local cancellation doesn't undo durable server write. JS Int payload limited to safe integers.
- TernUI controlled number input and enabled-state operations, dynamic form and reactive state. Full-stack reference persistent counter: compiled TernScript UI Wasm → local fixed route same-origin dev proxy → native TernScript typed POST → persistent TernDB. Actual Node/Wasm + simulated DOM + actual listening proxy/native backend/store: click +5 and +7→12, restart backend and load persisted 12. Wrong grants/origin, invalid input, duplicate pending, cancellation/late result suppression/dispose, invalid response and timeout tested. GET Float and mixed Int/Float/Bool POST ABI verified via actual native endpoints.
- Deliverable UI directory includes compiled app.wasm, HTML/CSS, checked contract, host, app bootstrap and explicit loopback proxy script. Actual desktop browser unavailable under prior isolation/policy; no claim of real browser rendering. Local UI README provides commands.

## Prior capabilities
See docs/PROGRESS-alpha8.md and earlier snapshots: native LLVM/Wasm scalar inference, fixed aggregates and tagged sums, checked affine ownership/Text and typed resource IR, native bounded timer/channel tasks, typed JSON GET/POST, bounded native HTTP, exact JSON schema, persistent checksummed TernDB/migrations, local pkg/fmt/lint/LSP/VSIX.

## Still incomplete toward 1.0
- General nested/generic aggregates, lifetime inference, whole-program typed MIR, advanced compiler optimization, native Windows/macOS/ARM targets.
- Generalized transactions, remote DB, owned request strings/recursive JSON schemas, async networking/TLS/HTTP2/WS, route groups/auth/observability.
- Rich UI layouts/components, general forms/router, SSR/hydration, actual GUI/browser verification.
- Remote registry/transitive solver, complete IDE, signed cross-platform releases, independent security review and representative 72-hour soak. Production 1.0 gate open; no false completion claim.

Next: broaden compiler type system/generic nested checked value types, improve reference full-stack UI/developer workflow, then hardening and remaining gates.

148 Rust tests and 15 typed frontend ABI/negative checks PASS; actual Wasm + live local proxy/backend/store simulated-DOM application passed two writes, restart read, grant/input/busy/cancel/error/deadline checks. All earlier regression suites passed (101 persistent store, 95 HTTP, 47 Text, 36 native/Wasm, 24 async, 4 language, client/package/LSP/UI). Rustfmt/Clippy warning denied and offline release. Unsigned Cargo SBOM 66 components, local VSIX and dist SHA-256 verified. Short local API 800/800 correct, 2286.67 RPS p95 5.370ms, 8 clients, no TLS/DB. Native Hello 14,376 bytes p95 1.352ms vs C same size 2.757ms; Wasm 163 bytes excluding bridge. No broad performance or 1.0 claim.
