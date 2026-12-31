#!/usr/bin/env python3
"""Build disposable exact Windows installer fixture from the local CI artifacts."""
import argparse
import hashlib
import json
import os
import pathlib
import re
import stat
import subprocess
import tomllib
import zipfile

root=pathlib.Path(__file__).resolve().parents[1]
parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument("compiler",type=pathlib.Path)
parser.add_argument("runtime",type=pathlib.Path)
parser.add_argument("output",type=pathlib.Path)
parser.add_argument("--backend",type=pathlib.Path)
args=parser.parse_args()
compiler,runtime,output=[p.resolve() for p in (args.compiler,args.runtime,args.output)]
data={
    "ternscript.exe":compiler.read_bytes(),
    "libtern_win_core_windows_x86_64.a":runtime.read_bytes(),
    "LICENSE":(root/"LICENSE").read_bytes(),
    "install-windows.ps1":(root/"scripts/install-windows.ps1").read_bytes(),
    "activate-windows.ps1":(root/"scripts/activate-windows.ps1").read_bytes(),
    "examples/hello.tern":(root/"examples/hello.tern").read_bytes(),
    "tests/fixtures/text_float/main.tern":(root/"tests/fixtures/text_float/main.tern").read_bytes(),
}
assert data["ternscript.exe"][:2]==b"MZ"
version=subprocess.check_output([compiler,"--version"],text=True).strip()
expected=tomllib.loads((root/"tools/cli/Cargo.toml").read_text())["package"]["version"]
assert version=="ternscript "+expected,version
assert data["libtern_win_core_windows_x86_64.a"].startswith(b"!<arch>\n")
profile="backend" if args.backend else "core"
if args.backend:
    data["libtern_full_windows_x86_64.a"]=args.backend.read_bytes()
    assert data["libtern_full_windows_x86_64.a"].startswith(b"!<arch>\n")
    for name in ("examples/terndb/main.tern","examples/terndb/ternscript.toml"):
        data[name]=(root/name).read_bytes()
data["PROFILE.json"]=json.dumps({"target":"windows-x86_64","profile":profile,"version":version,
    "source_commit":os.environ.get("GITHUB_SHA"),"requirements":"Windows x64; native LLVM-mingw 19.1.7 for compilation; external database connectors may require separately verified optional native DLLs; no WSL or Rust required to compile programs"}).encode()
data["sbom.cdx.json"]=(root/"docs/sbom.cdx.json").read_bytes()
assert json.loads(data["sbom.cdx.json"])["metadata"]["component"]["version"]==expected
for path in sorted((root/"vendor").rglob("*")):
    if path.is_file() and (re.match(r"(?i)^(license|licence|copying|copyright|notice|unlicense)([-_.].*)?$",path.name)
                           or any(x.lower() in ("licenses","licences") for x in path.relative_to(root/"vendor").parts[:-1])):
        data["licenses/vendor/"+path.relative_to(root/"vendor").as_posix()]=path.read_bytes()
rust=root/"docs/licenses/rust-1.89.0"
assert (rust/"licenses/Apache-2.0.txt").is_file() and (rust/"licenses/MIT.txt").is_file()
for path in sorted(rust.rglob("*")):
    if path.is_file():
        data["licenses/rust/"+path.relative_to(rust).as_posix()]=path.read_bytes()
data["README.txt"]=(f"{version} Windows x64 {profile} developer preview.\n"
    "Native Windows; no WSL. Compile with the pinned native LLVM-mingw 19.1.7 clang via TERN_CLANG.\n"
    "Run activate-windows.ps1 -LlvmRoot ABSOLUTE_VERIFIED_LLVM_ROOT to use ternscript in the current PowerShell window.\n"
    "No Rust/Cargo required for normal app builds. LLVM is not required to execute compiled programs.\n"
    "Backend archive includes embedded SQLite and native client code; external engines and optional verified driver DLLs are NOT bundled.\n"
    "Use only trusted driver files, permissions, and explicit credentials. This is a beta, not production certification.\n"
    "Preserve the license files. SBOM describes the whole workspace, not the exact binary closure.\n").encode()
data["SHA256SUMS"]="".join(f"{hashlib.sha256(b).hexdigest()}  {n}\n" for n,b in sorted(data.items())).encode()
with zipfile.ZipFile(output,"x",zipfile.ZIP_DEFLATED,compresslevel=6) as z:
    for name,body in data.items():
        i=zipfile.ZipInfo(name);i.create_system=3
        i.external_attr=(stat.S_IFREG|(0o755 if name.endswith(".exe") else 0o644))<<16
        z.writestr(i,body,compress_type=zipfile.ZIP_DEFLATED)
print(hashlib.sha256(output.read_bytes()).hexdigest())
