#!/usr/bin/env python3
"""Build the scoped Windows x64 developer ZIP and one-time native setup.

Inputs are exact, already built Windows PE/static archives and a matching
license-bearing Linux core release. No network or GitHub Actions are used.
"""
import argparse, hashlib, io, json, os, pathlib, re, stat, subprocess, sys, zipfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument("--build-dir",required=True,type=pathlib.Path)
parser.add_argument("--license-package",required=True,type=pathlib.Path)
parser.add_argument("--output-dir",required=True,type=pathlib.Path)
parser.add_argument("--source-commit",required=True)
parser.add_argument("--rustc",required=True,type=pathlib.Path)
parser.add_argument("--linker",required=True,type=pathlib.Path)
parser.add_argument("--editor-vsix",type=pathlib.Path,help="Exact built TernScript editor extension VSIX (default: build from source)")
args=parser.parse_args()
if args.editor_vsix is None:
    subprocess.run([sys.executable,str(ROOT/"scripts/build_vsix.py")],check=True)
    args.editor_vsix=ROOT/"dist/ternscript-0.1.83.vsix"
assert re.fullmatch(r"[0-9a-f]{40}",args.source_commit)
out=args.output_dir.resolve()
assert not out.is_relative_to(ROOT)
out.mkdir(parents=True,exist_ok=True)
build=args.build_dir.resolve()
def digest(data):return hashlib.sha256(data).hexdigest()
def sha(p):return digest(p.read_bytes())
files={}
def add(name, data, mode=0o644):
    assert name not in files and data,name
    files[name]=(data,mode)
compiler=(build/"ternscript.exe").read_bytes()
assert compiler[:2]==b'MZ' and b'1.0.0' in compiler
add("ternscript.exe",compiler,0o755)
add("libtern_win_core_windows_x86_64.a",(build/"libtern_win_core.a").read_bytes())
add("libtern_full_windows_x86_64.a",(build/"libtern_full.a").read_bytes())
with zipfile.ZipFile(args.license_package) as z:
    checks=dict((n,h) for h,n in (line.split("  ",1) for line in z.read("SHA256SUMS").decode().splitlines()))
    assert set(checks)==set(z.namelist())-{"SHA256SUMS"} and all(digest(z.read(n))==h for n,h in checks.items())
    profile=json.loads(z.read("PROFILE.json"))
    assert profile["version"]=="ternscript 1.0.0" and profile["source_commit"]==args.source_commit
    for name in z.namelist():
        if name in ("LICENSE","sbom.cdx.json") or name.startswith("licenses/"):
            add(name,z.read(name))
for path in (
    "examples/hello.tern","examples/terndb/main.tern","examples/terndb/ternscript.toml",
    "targets/wasm/run.mjs","targets/wasm/tern-host.mjs","targets/web/contract-client.mjs",
    "tests/test_fullstack_workflow.py","tests/test_dev_ui.mjs",
    "tests/test_windows_snapshot_contention_rc1.py",
):
    add(path,(ROOT/path).read_bytes())
for name in ("install-windows.ps1","activate-windows.ps1"):
    add(name,(ROOT/"scripts"/name).read_bytes())
info={"version":"ternscript 1.0.0","target":"windows-x86_64","profile":"backend",
      "runtime_variant":"compact","source_commit":args.source_commit,
      "runtime_archives":sorted(n for n in files if n.endswith(".a")),
      "scope":"Scoped native developer build. Use only with matching release verification evidence."}
add("PROFILE.json",(json.dumps(info,indent=2)+"\n").encode())
add("README.txt",("""TernScript 1.0.0 | Windows x64 scoped developer profile
Preferred: run the verified TernScript Setup executable once. It installs the
versioned profile, pinned LLVM/WASI/Node tools, and the user-local launcher.
No WSL, Git, Rust, or per-project setup. First missing-tool download can be
about 700 MiB. This ZIP also supports the offline versioned installer, with
a trusted complete SHA-256 and owner-private root.
Open a new terminal after setup: ternscript new myweb --template fullstack
Then cd myweb; ternscript dev . (local loopback).
Only validated supported features are qualified; check release evidence.
""").encode())
add("SHA256SUMS","".join(f"{digest(b)}  {n}\n" for n,(b,_) in sorted(files.items())).encode())
product=out/"TernScript-1.0.0-windows-x64.zip"
with zipfile.ZipFile(product,"x",compression=zipfile.ZIP_DEFLATED,compresslevel=9) as z:
    for name,(data,mode) in sorted(files.items()):
        i=zipfile.ZipInfo(name,date_time=(2026,1,1,0,0,0))
        i.create_system=3;i.external_attr=(stat.S_IFREG|mode)<<16
        z.writestr(i,data,compress_type=zipfile.ZIP_DEFLATED,compresslevel=9)
with zipfile.ZipFile(product) as z:
    assert z.testzip() is None and set(z.namelist())==set(files)
    assert all(z.read(n)==v[0] for n,v in files.items())
product_hash=sha(product)
launcher=out/"ternscript-launcher.exe"
bootstrap=out/"TernScript-1.0.0-setup.exe"
repair=out/"TernScript-Antigravity-Repair.exe"
base=[str(args.rustc.resolve()),"--edition","2021","--target","x86_64-pc-windows-gnu",
      "-C",f"linker={args.linker.resolve()}","-C","opt-level=s","-C","lto=fat",
      "-C","strip=symbols","-C","panic=abort"]
assert not launcher.exists() and not bootstrap.exists() and not repair.exists()
subprocess.run([*base,str(ROOT/"tools/setup/launcher.rs"),"-o",str(launcher)],check=True)
vsix=args.editor_vsix.resolve(strict=True)
with zipfile.ZipFile(vsix) as z:
    editor=json.loads(z.read("extension/package.json"))
    assert z.testzip() is None and editor["publisher"]=="akalira" and editor["name"]=="ternscript"
    assert editor["version"]=="0.1.83" and editor["contributes"]["languages"][0]["extensions"]==[".tern"]
env={**os.environ,"TERN_SETUP_PRODUCT":str(product),"TERN_SETUP_PRODUCT_SHA":product_hash,
     "TERN_SETUP_LAUNCHER":str(launcher),"TERN_SETUP_EDITOR_VSIX":str(vsix),"TERN_SETUP_EDITOR_SHA":sha(vsix)}
subprocess.run([*base,str(ROOT/"tools/setup/bootstrap.rs"),"-o",str(bootstrap)],env=env,check=True)
subprocess.run([*base,str(ROOT/"tools/setup/editor-repair.rs"),"-o",str(repair)],env=env,check=True)
assert all(p.read_bytes()[:2]==b"MZ" for p in (launcher,bootstrap,repair))
for p in (product,launcher,bootstrap,repair):
    print(p.name,p.stat().st_size,sha(p))
