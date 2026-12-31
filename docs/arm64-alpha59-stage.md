# Linux ARM64 portability feasibility — staged
29 Dec 19:27 WIB. Separate source stage during alpha.58 Linux regression.
- Official Rust 1.85.1 aarch64-unknown-linux-gnu target installed;
  Debian trixie signed index verified for ARM64 (SHA256
  5b9a010e6730e4019e90fcb81c92ad59f061955890d691b7d111637d3f8d3dab),
  exact authenticated AMD64 aarch64 cross compiler/QEMU-user and ARM64
  LLVM19/system library packages downloaded and hash verified/extracted
  into isolated workspace, no host system install.
- Compiler LLVM AArch64 target info/target/MC/asm-printer initialization
  added in stage, preserves X86/Wasm; native CLI Rust host-correct
  wasm-ld sysroot fallback uses env::consts::ARCH on Linux.
- Cross Clippy -D warnings and release build pass, actual ARM64 ELF PIE
  TernScript CLI 2,099,656 B, linked ARM64 libLLVM.so.19.1 and libc.
  Actual ARM64 instruction execution under QEMU user-mode emulation:
  version/check, eight source programs compiled to ARM64 ELF by emulated
  ARM64 TernScript compiler using isolated host aarch64 GCC link wrapper,
  executed under QEMU, all exact stdout. Hello, calculator, control,
  modules, arithmetic, nested, scalar ownership, variants, 67,480–67,552 B.
  Invalid source denied; ARM64 compiler also produced a 164 B Wasm file,
  actual Node Wasm output Hello verified. test_arm64_qemu.py and
  arm64-qemu-results.json hold evidence. Real ARM64 hardware not yet
  tested; not full runtime/DB/browser platform parity, depends on
  external ARM64 LLVM19/C linker/runtime.
- User was informed actual QEMU engine-level results and distinction
  from actual ARM64 hardware. Next integrate small source changes after
  alpha.58 checkpoint fixed, add Linux ARM64 native CI runner when
  authorized/available. Avoid claiming native hardware or macOS support
  before evidence. Keep normal Linux x86-64 behavior intact.
