# Actual alpha.58 Windows user verification, 2026-12-29 19:45 WIB
Native PowerShell 7.7.1 and LLVM-mingw clang 19.1.7 with the alpha.58
preview. Both examples built and ran directly: windows_memory_json
printed exact Dana / 42 / true / 2, and text printed correct byte and
Unicode scalar counts 31 / 26. Text display had mojibake on emulated/OEM
console code page for em dash and emoji. This demonstrates actual native
memory runtime and JSON execution; Unicode visual output is not yet
correct in the default console. User advised to test with chcp 65001,
and test typed List separately. No full Windows platform parity claimed.
Follow-up: design Windows console UTF-16 output while preserving redirected
UTF-8 byte output, C stream ordering, and minimal scalar executables.
19:48 WIB follow-up: chcp 65001 did not fix the mojibake, but the typed
List example printed exact 5.5 / true / No price. Confirmed three Windows
examples executing successfully with a real visual Unicode defect.
User explicitly requested correction. Alpha.60 staged code now targets
Win32 WriteConsoleW for scalar String, Rust Unicode stdout for dynamic
Text and UTF-8 for redirected pipes/files without changing console code
pages. Chunk/partial/error host mocks pass; actual Windows verification
pending.
