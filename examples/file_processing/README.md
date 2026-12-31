# Bounded native file processing (Linux)

Run from the extracted TernScript root. Prepare synthetic input in a private
directory (existing files are not overwritten):

```sh
input_dir="$(mktemp -d)"
chmod 700 "$input_dir"
(umask 077; printf 'Halo TernScript 🌊\n' > "$input_dir/input.txt")
TERN_ALLOW_FS_READ=input.txt TERN_FS_READ_DIR="$input_dir" \
    ./dist/ternscript-linux-x86_64 run examples/file_processing/main.tern
```

This actual application counts UTF-8 bytes and Unicode scalars, checks for a
literal substring, and prints a transformed independent Text owner. It does
not write any file. Both the manifest's static basename and the operator's
separate input directory and allowlist are required. The operator directory
must be canonical absolute, owner0700, the input regular owner0600 with one
link, no symlink in the path; maximum 64KiB, UTF-8 without NUL. Missing or
invalid input exits 77. Never pass unrelated or sensitive files to an
application you do not trust; this capability is intentionally read-only.
