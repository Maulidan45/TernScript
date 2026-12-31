# Actual Windows Unicode correction, 2026-12-29 20:01 WIB
User screenshot of native PowerShell 7.7.1, compiler 0.1.0-alpha.60.
Using existing LLVM-mingw 19.1.7, both examples/text/main.tern and
examples/windows_unicode/main.tern compiled and ran; no target triple
warning appeared. Dynamic Text displays em dash, wave emoji and exact
counts 31/26. Mixed scalar, interpolation, dynamic Text and JSON
displayed accented Latin, CJK, Arabic codepoints and wave emoji, followed
by 42 and Éka. No OEM mojibake from prior .58 reproduction. Rendering
direction/shaping depends on terminal font and renderer; strict UTF-8
redirected byte validation and IO/task suite separately requested.
This is actual Windows evidence for the scoped Unicode fix, not full OS
runtime or production certification. Do not include the user's private
screenshot or path in release.
