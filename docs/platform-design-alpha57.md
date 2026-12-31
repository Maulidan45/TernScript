# Cross-platform is a required release gate (Dana, 29 Dec 17:47 WIB)

User explicitly wants TernScript to be used by developers on Windows
**without WSL**, Linux, iOS and other devices. Do not mark a target supported
from an object cross-build, a workflow file alone, or a synthetic demo.
Prioritize real native Windows developer CLI after footprint milestone,
then Linux ARM64/macOS, mobile development paths. This is an independent
critical release gate, ahead of version-number churn; registry/signing
still required. No direct claim iOS native CLI already works.

## Concrete first milestone: native Windows compiler core + real target CI

Current compiler/src/llvm.rs hardlinks Linux libLLVM.so.19.1 and initializes
X86/Wasm only; tools/cli/src/main.rs assumes Linux ELF linker switches and
Unix temp directory uid/dev/inode/mode. managed.rs/dev_tools.rs/ssg.rs and
runtime private credentials/DB drivers/shutdown use platform-specific
libc. Avoid bypassing secure file handling or permissions merely to build.
Design a platform backend boundary; keep existing Linux in-process LLVM19
and full checked runtime unaffected. Evaluate external pinned Clang/LLVM
IR compiler backend selected at compile time for native Windows/macOS
(no Linux LLVM suffix hardcoded), explicit OS target triple and linker
driver, safe argument arrays, no shell interpolation. Windows native
COFF/.exe with native Windows LLVM + C toolchain (e.g. MinGW/clang),
Mac Mach-O and Linux ELF. For initial Windows native core, no unsupported
capability grants: fail closed with precise diagnostics if platform
runtime not ported. Keep full feature parity as outstanding until verified,
not a 1.0 claim. Windows private temporary/output safety must use actual
Windows file identity/reparse/DACL checks; do not weaken source/lock
integrity and cleanup. Platform-specific modules where needed.

Check environment availability for native Windows/ARM/macOS; use actual
authorized environments and pinned remote CI workflow when possible.
No user machine or repo mutations without authorization. Current cloud
only Linux x86_64 Rust target installed; LLVM19 lld-link exists, no
observed Wine/MinGW/Windows host. COFF cross-build can verify format only,
not Windows runtime. Prepare CI jobs and test manifests, actual target
execution evidence required before claiming. If only core feasible in
initial milestone, build/check/run real Hello, arithmetic, arrays/records,
Option/Result, modules and Wasm on target, no unavailable feature claims.
Broader Windows runtime: port private file permissions (ACL, reparse,
hard links), persistent DB durable IO and driver loading, console control
shutdown, TLS transport and per-user grants; validate negative tests on
actual OS. macOS x86_64/arm64 needs Mach-O linkage and target init and
system library paths; Linux ARM64 native LLVM target and actual runtime.

## Mobile developer path

Distinguish developing from phone/tablet and deploying generated apps.
Portable editor/compiler frontend, language service and bounded
local interpreter or Wasm playground can enable on-device authoring/
testing without unverified JIT or pretending iOS can run Linux CLI; future
native app builds integrate approved platform SDKs/toolchains, verify in
real Android/iOS devices/simulator. Mobile UI Wasm already usable in
browser in known tested subset, but browser/mobile matrix must run.
Do not promise native iOS compiler installation until Apple-supported
execution/build workflow is researched and validated. No bypass of
platform signing/sandbox restrictions. Provide actual instructions and
examples after validation. User's simple syntax, low footprint, speed,
full-stack and security principles remain unchanged.

## Portability feasibility probe (29 Dec 18:17 WIB)
- Only Linux cloud is attached; no Windows execution environment.
- Official Rust 1.85.1 Windows GNU target installed. Isolated Debian
  MinGW GCC 14.2/binutils cross toolchain: verified signed Debian trixie
  InRelease, exact index SHA256 and all six package hashes and sizes.
  A small Rust console probe cross-linked successfully as PE32+ x86-64.
- Separate throwaway Linux-side LLVM19 emitter with explicit Windows GNU
  triple plus correct Windows CRT `_write(i32, ptr, i32)` diagnostic ABI
  successfully generated and linked seven real TernScript programs
  (Hello, calculator, control, arithmetic, nested aggregates, scalar
  ownership, Option/Result) to stripped PE32+ x86-64 executables.
  This is cross-link proof only; no Windows execution yet, no change
  to alpha.56 production code or Linux ABI. Use proper target-aware IR
  generation rather than string replacement in the actual implementation.
- Windows developer toolchain should support check/IR without external
  LLVM; external explicitly pinned LLVM clang and target C linker for
  build, with Win32 DACL/reparse/identity-safe temporary paths. Unsupported
  native runtime capabilities denied until implemented and tested.
- Track separately native compiler host, compiled app target, and device
  edit→run→export workflow. iOS browser authoring and native signed iOS
  app development are separate requirements.
