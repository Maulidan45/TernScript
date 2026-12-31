#!/usr/bin/env python3
"""Bundle a trusted Linux all-compact profile with one-command local setup."""
import argparse,hashlib,json,pathlib,stat,subprocess,sys,zipfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
p=argparse.ArgumentParser(description=__doc__)
p.add_argument("profile",type=pathlib.Path)
p.add_argument("output",type=pathlib.Path)
p.add_argument("--editor-vsix",type=pathlib.Path,help="Exact built TernScript editor extension VSIX (default: build from source)")
a=p.parse_args()
if a.editor_vsix is None:
    subprocess.run([sys.executable,str(ROOT/"scripts/build_vsix.py")],check=True)
    a.editor_vsix=ROOT/"dist/ternscript-0.1.84.vsix"
vsix=a.editor_vsix.read_bytes()
vsix_hash=hashlib.sha256(vsix).hexdigest()
with zipfile.ZipFile(a.editor_vsix) as z:
    editor=json.loads(z.read("extension/package.json"))
    assert z.testzip() is None and editor["publisher"]=="ternscript" and editor["name"]=="ternscript" and editor["version"]=="0.1.84"
zipdata=a.profile.read_bytes()
sha=hashlib.sha256(zipdata).hexdigest()
with zipfile.ZipFile(a.profile) as z:
    info=json.loads(z.read("PROFILE.json"))
    assert info["version"]=="ternscript 1.0.0" and info["profile"]=="all" and info["runtime_variant"]=="compact" and info["target"]=="linux-x86_64"
    checks={n:h for h,n in (line.split("  ",1) for line in z.read("SHA256SUMS").decode().splitlines())}
    assert set(checks)==set(z.namelist())-{"SHA256SUMS"} and all(hashlib.sha256(z.read(n)).hexdigest()==h for n,h in checks.items())
name="TernScript-1.0.0-linux-x86_64.zip"
wrapper='#!/usr/bin/env bash\nset -euo pipefail\nDIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"\nexec bash "$DIR/setup-linux.sh" "$DIR/'+name+'" "'+sha+'" "'+vsix_hash+'" "$@"\n'
files={name:(zipdata,0o644),"setup.sh":(wrapper.encode(),0o755),"ternscript-editor.vsix":(vsix,0o644)}
for path,source in [("install-editors.py","scripts/install-editors.py"),("setup-linux.sh","scripts/setup-linux.sh"),("install_local.py","scripts/install_local.py"),
                    ("targets/wasm/run.mjs","targets/wasm/run.mjs"),("targets/wasm/tern-host.mjs","targets/wasm/tern-host.mjs")]:
    files[path]=((ROOT/source).read_bytes(),0o644)
files["README.txt"]=(b"TernScript 1.0.0 Linux x86-64 setup\nVerify the trusted bundle SHA256; extract then run bash setup.sh once.\nSupported automatic setup uses Debian/Ubuntu apt with LLVM19 available.\nOptional editor integration: default offer in interactive setup, --editor-integration for unattended opt-in, --no-editor-integration to skip. No marketplace downloads.\nNo Git or per-project installation. Reopen terminal, then use ternscript new myweb --template fullstack.\n",0o644)
out=a.output.resolve()
assert not out.exists() and not out.is_relative_to(ROOT)
with zipfile.ZipFile(out,"x",compression=zipfile.ZIP_DEFLATED,compresslevel=9) as z:
    for name,(data,mode) in sorted(files.items()):
        i=zipfile.ZipInfo(name,date_time=(2026,1,1,0,0,0));i.create_system=3;i.external_attr=(stat.S_IFREG|mode)<<16
        z.writestr(i,data,compress_type=zipfile.ZIP_DEFLATED,compresslevel=9)
with zipfile.ZipFile(out) as z:
    assert z.testzip() is None and all(z.read(n)==v[0] for n,v in files.items())
print(out.name,out.stat().st_size,hashlib.sha256(out.read_bytes()).hexdigest())
