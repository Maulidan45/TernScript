# Alpha.76 gate 3 - verified scoped developer installation and portable platform previews (30 December WIB)

The initial Linux x86-64 developer installation scope is verified. Windows native portable installer remains a preview, not physically tested at this version; QEMU ARM64 is not physical hardware. Mac/iOS and other mobile native toolchains remain unverified. This is not stable 1.0.

- 254 Rust tests passed, 1 existing ignored; workspace Clippy and fresh release build.
- PASS 25 install/upgrade/doctor/native compile/run/corrupt archive denial operations; actual local Linux x86-64.
- PASS 21 installed-compiler fullstack browser operations, native runtime no Node PATH, restart persistence.
- PASS 162 Windows package checks (PE and exact bytes only; native PowerShell install/run unverified)
- PASS 178 ARM64 portable package checks, actual QEMU compiler and generated native Hello/Float execution; not physical hardware.
- 99/99 source gates, 141 exact distribution artifacts, exact post and 9 isolated installation profiles. 35 Windows cross-linked preview executables and 29 actual ARM QEMU examples. 200 exact default-Node trap/exit runs.
- Pinned dependency audit 82 records, zero known advisories or informational warnings; offline yank status not checked.
- Version-private root, trusted whole ZIP SHA256, exact manifest, bounded extraction, no unsafe paths/links or overwrite, no admin or global PATH change. The user can select an installed version; earlier versions and project files survive upgrade. Python only for Linux setup; compiler still needs compatible LLVM19/C linker. Windows requires native Windows LLVM-mingw for compile, separate Wasm linker/toolchain; no user physical test claimed.
- Next alpha.77 representative load/efficiency and private main push. Independent security and actual deployment review .78; frozen representative continuous 72h soak .79 remain. Private main currently alpha.72.

See docs/platform-alpha76-plan.md, platform package checksums and exact logs.
