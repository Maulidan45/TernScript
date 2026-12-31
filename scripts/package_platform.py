#!/usr/bin/env python3
"""Build exact portable Windows x64 or Linux ARM64 developer preview archives."""
import argparse, hashlib, json, pathlib, stat, subprocess, zipfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
DIST=ROOT/"dist"
parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument("target",choices=("windows-x86_64","linux-arm64"))
parser.add_argument("output",type=pathlib.Path)
parser.add_argument("--license-package",required=True,type=pathlib.Path,help="matching verified Linux core package")
args=parser.parse_args()
out=args.output.resolve()
assert not out.is_relative_to(ROOT) and not out.exists(),"choose a new output outside source"
def digest(data):return hashlib.sha256(data).hexdigest()
checks=dict((name,h) for h,name in (line.split("  ",1) for line in (DIST/"SHA256SUMS").read_text().splitlines()))
def artifact(name):
    b=(DIST/name).read_bytes()
    assert digest(b)==checks[name],name
    return b
version=subprocess.check_output([DIST/"ternscript-linux-x86_64","--version"],text=True).strip()
# Never label a historical PE/ARM preview with the current Linux CLI
# release. This is a packaging guard, not native execution verification.
preview_name = ("ternscript-windows-x86_64-preview.exe" if args.target=="windows-x86_64"
                else "ternscript-linux-arm64-preview")
preview=artifact(preview_name)
version_token=version.removeprefix("ternscript ").encode("ascii")
assert version.startswith("ternscript ") and version_token in preview, "preview binary is not the matching release; rebuild on target"
files={}
def add(name,data,mode=0o644):
    assert name not in files,name
    files[name]=(data,mode)
with zipfile.ZipFile(args.license_package) as z:
    sums=dict((n,h) for h,n in (line.split("  ",1) for line in z.read("SHA256SUMS").decode().splitlines()))
    assert set(sums)==set(z.namelist())-{"SHA256SUMS"} and all(digest(z.read(n))==h for n,h in sums.items())
    assert json.loads(z.read("PROFILE.json"))["version"]==version
    for n in z.namelist():
        if n in ("LICENSE","sbom.cdx.json") or n.startswith("licenses/"):add(n,z.read(n))
for name in ("examples/hello.tern","tests/fixtures/text_float/main.tern"):
    add(name,(ROOT/name).read_bytes())
if args.target=="windows-x86_64":
    add("ternscript.exe",artifact("ternscript-windows-x86_64-preview.exe"),0o755)
    archive="libtern_win_core_windows_x86_64.a"
    add(archive,artifact(archive))
    profile="core"
    add("install-windows.ps1",(ROOT/"scripts/install-windows.ps1").read_bytes())
    add("test-installed-windows.ps1",(ROOT/"tests/test_installed_windows.ps1").read_bytes())
    requirements="Native Windows x64, no WSL. Check/version do not need LLVM; native build requires trusted LLVM-mingw 19.1.7 clang and its sysroot; Wasm requires a separate full LLVM19.1.7 clang/wasm-ld. Unsupported native HTTP/database/filesystem capabilities fail closed."
    scope="Windows PE cross-linked preview. Native physical installation/upgrade/execution requires actual Windows verification; previous versions do not certify this one."
else:
    add("ternscript",artifact("ternscript-linux-arm64-preview"),0o755)
    for name in ("text","task","full"):
        add(f"libtern_{name}.a",artifact(f"libtern_{name}_linux_arm64_preview.a"))
    profile="arm-runtime"
    add("install-local.py",(ROOT/"scripts/install_local.py").read_bytes())
    add("targets/wasm/run.mjs",(ROOT/"targets/wasm/run.mjs").read_bytes())
    add("targets/wasm/tern-host.mjs",(ROOT/"targets/wasm/tern-host.mjs").read_bytes())
    requirements="Linux AArch64, compatible glibc, system LLVM19 and native C linker; WebAssembly requires wasm-ld. No Rust required to compile consumer apps."
    scope="AArch64 ELF preview: actual instruction execution via QEMU, not native physical ARM or installer certification."
info={"version":version,"target":args.target,"profile":profile,"runtime_variant":"compact","system_requirements":requirements,"scope":scope,"runtime_archives":sorted(n for n in files if n.endswith(".a"))}
add("PROFILE.json",(json.dumps(info,indent=2)+"\n").encode())
add("README.txt",f"{version}\n{scope}\n{requirements}\nVerify the complete archive SHA256 from the trusted release before extracting or using the installer. No automatic downloads, system PATH changes, or admin privileges. Keep licenses.\n".encode())
add("SHA256SUMS","".join(f"{digest(b)}  {n}\n" for n,(b,_) in sorted(files.items())).encode())
with zipfile.ZipFile(out,"x",zipfile.ZIP_DEFLATED,compresslevel=9) as z:
    for n,(b,mode) in sorted(files.items()):
        i=zipfile.ZipInfo(n,date_time=(2026,1,1,0,0,0));i.create_system=3;i.external_attr=(stat.S_IFREG|mode)<<16
        z.writestr(i,b,compress_type=zipfile.ZIP_DEFLATED,compresslevel=9)
with zipfile.ZipFile(out) as z:
    assert z.testzip() is None and set(z.namelist())==set(files)
    assert all(z.read(n)==b for n,(b,_) in files.items())
print(args.target,len(files),"exact files",out.stat().st_size,"bytes SHA256",digest(out.read_bytes()),scope)
