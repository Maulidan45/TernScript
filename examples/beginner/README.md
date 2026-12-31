# Belajar TernScript

Jalankan kode yang sama secara native atau WebAssembly:

```sh
ternscript run examples/beginner/main.tern
ternscript build examples/beginner/main.tern --target wasm -o belajar.wasm
node targets/wasm/run.mjs belajar.wasm
```

Hasil keduanya:

```
45000
40000
Total belanja: Rp40000
42
Masukan bukan bilangan bulat
```

`fn` mendefinisikan fungsi; tipe pada contoh pertama diinferensikan.
`let` tidak bisa diassign ulang, `var` bisa. Perulangan tanpa titik koma.
Int adalah bilangan bulat bertanda 64 bit, overflow ditolak saat runtime.
Text adalah data UTF-8 yang dimiliki; compiler mengurus pembersihan saat
scope berakhir. `text.from_int` membuat Text dari angka, `text.trim`
membersihkan spasi/tab/CR/LF ASCII, dan `text.parse_int` mengembalikan
`Option<Int>`. Gunakan `match`: `Some(angka)` berarti berhasil,
`None` berarti masukan tidak valid, bukan null atau crash.

Untuk API, lihat `examples/typed_route` dan `examples/server_rendered`.
Untuk frontend + backend, jalankan
`ternscript new my_notes --template fullstack` dan baca README proyek.
Izin runtime tetap harus diberikan eksplisit; native saat ini Linux x86-64.
Bahasa masih alpha: contoh ini diuji, bukan bukti bahwa seluruh bahasa
lebih mudah dari Python atau production-ready.

Contoh lookup tanpa error indeks:

```sh
ternscript run examples/beginner/safe_lookup.tern
```

`collections.try_get` mengembalikan `Option<Int>`, sehingga
indeks 5 dalam daftar 3 angka menghasilkan `None`; program mencetak
`Data tidak ditemukan`.

### Lightweight prebuilt developer setup (Linux alpha.41)

A developer using the prebuilt TernScript compiler does not need Cargo or
Rust to compile an application. A system LLVM 19 library and C linker
remain required for native builds. For Wasm, choose a standalone LLVM 19
linker (e.g. Debian lld-19's wasm-ld) sharing the system LLVM library,
instead of installing another Rust toolchain just to obtain rust-lld:

```bash
export TERN_WASM_LD=/usr/lib/llvm-19/bin/wasm-ld
ternscript build examples/hello.tern --target wasm --profile size -o hello.wasm
```

Actual prebuilt-only test used the official Debian lld-19 package
19.1.7-3+b1 from https://packages.debian.org/trixie/amd64/lld-19/download
(SHA-256 756a805e8811d527dd2b5417f016c9342b8631fa9c1ddcd56265c13ae33bf3a4),
verified and extracted rootlessly for testing. Both native and Wasm
build without Rust/Cargo on PATH; no duplicate 154 MB Rust LLVM library
loaded. The actual compiler and standalone linker file sizes total about
8.05 MB, **in addition to** existing shared system dependencies (16 unique files, 166.9 MB in this test), C
toolchain, and selected optional native runtime archives. This is not a
clean-install total. See docs/developer-size-alpha41.json.
