TernScript Offline Playground — development preview
===================================================

Ekstrak ZIP, buka playground.html dengan browser modern.
Tidak perlu Node.js, Rust, LLVM, WSL, atau internet.
- Run menjalankan subset scalar TernScript secara lokal dalam Wasm Worker.
- Check memakai lexer/parser/type checker TernScript asli.
- Save .tern menyimpan kode yang sedang diedit.
- Contoh: Hello, kalkulator/factorial, loop, dan checked overflow.

Preview ini bukan compiler executable native. Modul/import, database,
HTTP, file input, dynamic Text/List dan fitur async tidak dapat dijalankan
di evaluator scalar ini. Limit sumber/output 16 KiB, steps 50.000,
depth panggilan 64, batas memori Wasm 32 MiB, timeout Worker 5 detik.
Representasi cetak Float pada preview dapat berbeda dari runtime native.
Tidak menyimpan atau mengirim kode ke server.

Verifikasi: 6 unit test, Clippy tanpa warning, 87 pemeriksaan di sandboxed Chrome dan 87 di WebKit Linux,
masing-masing versi desktop dan viewport mobile, termasuk source
export, data literal, pembatasan, dan tanpa network request. Belum diuji
pada perangkat iOS/Android asli atau Safari hardware. WebKit Linux bukan perangkat iPhone. Jika browser ponsel hanya
menampilkan preview file dan tidak menjalankan JavaScript, buka HTML
dari browser yang mendukung file lokal, atau host statis secara terpisah.
Jangan mematikan proteksi browser.

Lisensi TernScript Apache-2.0, Rust library notices disertakan.
