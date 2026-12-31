#!/usr/bin/env bash
# One-time setup for the scoped Linux x86-64 developer release.
# Run from the trusted release bundle. No per-project dependency install.
set -euo pipefail
archive=${1:?trusted release archive required}
digest=${2:?trusted release SHA256 required}
editor_digest=${3:-}
editor_choice=ask
if (( $# >= 3 )); then shift 3; else shift 2; fi
for option in "$@"; do
    case "$option" in
        --editor-integration) editor_choice=yes ;;
        --no-editor-integration) editor_choice=no ;;
        *) printf 'Unknown setup option: %s\n' "$option" >&2; exit 2 ;;
    esac
done
if [[ "$editor_choice" == ask ]]; then
    editor_choice=no
    if [[ -n "$editor_digest" && -t 0 ]]; then
        read -r -p 'Automatically install TernScript language extension and icon in detected compatible editors? [Y/n] ' reply || reply=n
        case "$reply" in ""|y|Y|yes|YES|Yes) editor_choice=yes;; esac
    fi
fi
root="${HOME:?}/.local/share/TernScript"
versions="$root/versions"
bin="$HOME/.local/bin"
tools="$root/toolchains"
case "$(uname -s):$(uname -m)" in Linux:x86_64) ;; *) echo "Linux x86-64 required" >&2; exit 1;; esac
[[ "$digest" =~ ^[0-9a-fA-F]{64}$ ]] || { echo "Invalid release SHA256" >&2; exit 1; }
archive="$(realpath "$archive")"
printf '%s  %s\n' "$digest" "$archive" | sha256sum -c -
# Same-version verified updates can coexist. Never replace a package directory
# that an existing process may still be using.
versions="$versions/${digest,,}"
umask 077
for dir in "$root" "$versions" "$tools" "$bin"; do
    [[ "$(realpath -m "$dir")" = "$(realpath -ms "$dir")" ]] || { echo "Setup path traverses a symlink: $dir" >&2; exit 1; }
    mkdir -p "$dir"
    [[ ! -L "$dir" && -O "$dir" ]] || { echo "Unsafe setup path: $dir" >&2; exit 1; }
done
chmod 700 "$root" "$versions" "$tools"
bin_mode="$(stat -c '%a' "$bin")"
(( (8#$bin_mode & 0022) == 0 )) || { echo "User bin directory is writable by another account." >&2; exit 1; }
# Use the system package manager only for the necessary native tooling.
missing=()
command -v python3 >/dev/null || missing+=(python3)
command -v cc >/dev/null || missing+=(gcc libc6-dev binutils)
if ! { /sbin/ldconfig -p 2>/dev/null || true; } | grep -F 'libLLVM.so.19.1' >/dev/null; then
    missing+=(libllvm19)
fi
if ! command -v wasm-ld-19 >/dev/null && ! command -v wasm-ld >/dev/null; then
    missing+=(lld-19)
fi
if ! command -v node >/dev/null || ! node -e 'process.exit(Number(process.versions.node.split(".")[0])>=20?0:1)' >/dev/null 2>&1; then
    command -v curl >/dev/null || missing+=(curl ca-certificates)
    command -v xz >/dev/null || missing+=(xz-utils)
fi
if (( ${#missing[@]} )); then
    command -v apt-get >/dev/null || { echo "This automatic setup requires a Debian/Ubuntu apt environment with LLVM 19 available." >&2; exit 1; }
    echo "One-time system prerequisites: ${missing[*]}"
    if [[ $EUID -eq 0 ]]; then elevate=(); else command -v sudo >/dev/null || { echo "sudo required to install system prerequisites" >&2; exit 1; }; elevate=(sudo); fi
    "${elevate[@]}" apt-get update
    "${elevate[@]}" apt-get install -y "${missing[@]}"
fi
if command -v wasm-ld-19 >/dev/null; then wasm_ld="$(command -v wasm-ld-19)"; else wasm_ld="$(command -v wasm-ld)"; fi
"$wasm_ld" --version
if command -v node >/dev/null && node -e 'process.exit(Number(process.versions.node.split(".")[0])>=20?0:1)' >/dev/null 2>&1; then
    node_bin="$(command -v node)"
else
    node_root="$tools/node-v26.12.1-linux-x64"
    if [[ ! -d "$node_root" ]]; then
        stage="$(mktemp -d "$tools/.node-XXXXXX")"
        trap 'rm -rf -- "$stage"' EXIT
        url='https://nodejs.org/dist/v26.12.1/node-v26.12.1-linux-x64.tar.xz'
        hash='6170b2d474e1c626f43cff3adc118df9fe3b573258a4fc3d850c8dbc6b079bbd'
        echo "Downloading the pinned Node.js runtime once..."
        curl -fL --retry 2 --proto '=https' --proto-redir '=https' "$url" -o "$stage/node.tar.xz"
        printf '%s  %s\n' "$hash" "$stage/node.tar.xz" | sha256sum -c -
        tar -xJf "$stage/node.tar.xz" --no-same-owner --no-same-permissions -C "$stage"
        "$stage/node-v26.12.1-linux-x64/bin/node" --version | grep -Fx 'v26.12.1'
        mv -T --no-clobber "$stage/node-v26.12.1-linux-x64" "$node_root"
        [[ -x "$node_root/bin/node" ]]
        rm -rf -- "$stage"; trap - EXIT
    fi
    node_bin="$node_root/bin/node"
    "$node_bin" --version | grep -Fx 'v26.12.1'
fi
here="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
final="$versions/1.0.0-all-compact"
if [[ -d "$final" ]]; then
    [[ ! -L "$final" && -O "$final" ]] || { echo "Unsafe installed version" >&2; exit 1; }
    # The signed/verified release archive is the reference, not a modifiable
    # checksum file in the installed directory.
    python3 -I -B - "$archive" "$final" <<'PY'
import hashlib,sys,zipfile,pathlib
archive,root=sys.argv[1],pathlib.Path(sys.argv[2])
with zipfile.ZipFile(archive) as z:
    for name in z.namelist():
        p=root/name
        if (not p.is_file() or p.is_symlink()
                or p.resolve().relative_to(root.resolve()) != pathlib.Path(name)
                or hashlib.sha256(p.read_bytes()).digest()!=hashlib.sha256(z.read(name)).digest()):
            raise SystemExit("Cached installation integrity check failed: "+name)
PY
    cli="$final/ternscript"
else
    cli="$(python3 -I -B "$here/install_local.py" "$archive" --sha256 "$digest" --root "$versions")"
fi
"$cli" --version | grep -Fx 'ternscript 1.0.0'
# Publish a narrow launcher, not global environment variables.
python3 -I -B - "$bin/ternscript" "$cli" "$wasm_ld" "$node_bin" <<'PY'
import os,shlex,sys,tempfile,pathlib
out=pathlib.Path(sys.argv[1])
cli,ld,node=map(shlex.quote,sys.argv[2:])
if out.exists() or out.is_symlink():
    if not out.is_file() or out.is_symlink() or not out.read_text().startswith("#!/bin/sh\n# TernScript user-local launcher\n"):
        raise SystemExit("Refusing to replace unrelated command")
body=f'#!/bin/sh\n# TernScript user-local launcher\nexport TERN_WASM_LD={ld}\nexport TERN_NODE={node}\nexec {cli} "$@"\n'
fd,temp=tempfile.mkstemp(prefix=".tern-launcher-",dir=out.parent)
try:
    with os.fdopen(fd,'w') as f: f.write(body); f.flush(); os.fchmod(f.fileno(),0o700); os.fsync(f.fileno())
    os.replace(temp,out)
finally:
    if os.path.exists(temp): os.unlink(temp)
PY
smoke="$(mktemp -d "$root/.smoke-XXXXXX")"
trap 'rm -rf -- "$smoke"' EXIT
printf 'print("Hello, TernScript!")\n' > "$smoke/main.tern"
"$bin/ternscript" build "$smoke/main.tern" --profile size -o "$smoke/hello"
[[ "$("$smoke/hello")" = 'Hello, TernScript!' ]]
"$bin/ternscript" build "$smoke/main.tern" --target wasm --profile size -o "$smoke/hello.wasm"
[[ "$("$node_bin" "$here/targets/wasm/run.mjs" "$smoke/hello.wasm")" = 'Hello, TernScript!' ]]
(cd "$smoke"; "$bin/ternscript" new smoke-web --template fullstack; test -f smoke-web/server.tern && test -f smoke-web/ui/main.tern)
if [[ ":$PATH:" != *":$bin:"* ]]; then
    if [[ ( ! -e "$HOME/.profile" && ! -L "$HOME/.profile" ) || ( -f "$HOME/.profile" && ! -L "$HOME/.profile" && -O "$HOME/.profile" ) ]]; then
        if ! grep -Fq '# TernScript user-local PATH' "$HOME/.profile" 2>/dev/null; then
            printf '\n# TernScript user-local PATH\nexport PATH="$HOME/.local/bin:$PATH"\n' >> "$HOME/.profile"
        fi
    else
        echo "Refused to modify an unusual .profile; use $bin/ternscript directly." >&2
    fi
fi
echo 'Native, WebAssembly and project-creation smoke tests passed.'
if [[ "$editor_choice" == yes ]]; then
    if ! python3 -I -B "$here/install-editors.py" "$here/ternscript-editor.vsix" "$editor_digest"; then
        echo "Optional editor integration did not complete. TernScript compiler remains installed." >&2
    fi
fi
echo 'Open a new login terminal or restart your IDE.'
echo 'ternscript new myweb --template fullstack'
echo 'cd myweb'
echo 'ternscript dev .'
