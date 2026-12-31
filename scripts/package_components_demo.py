#!/usr/bin/env python3
"""Portable local-browser demo, no compiler/runtime installation required."""
import hashlib,pathlib,sys,zipfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
out=pathlib.Path(sys.argv[1]).resolve()
assert not out.is_relative_to(ROOT) and not out.exists()
demo=ROOT/"examples/components"
files={name:(demo/name).read_bytes() for name in ("index.html","style.css","app.mjs","app.wasm","tern-host.mjs","main.tern","counter.tern","ternscript.toml","README.md")}
files["LICENSE"]=(ROOT/"LICENSE").read_bytes()
assert files["app.wasm"]==(ROOT/"dist/components.wasm").read_bytes()
assert files["tern-host.mjs"]==(ROOT/"targets/wasm/tern-host.mjs").read_bytes()
files["SHA256SUMS"]="".join(f"{hashlib.sha256(b).hexdigest()}  {n}\n" for n,b in sorted(files.items())).encode()
with zipfile.ZipFile(out,"x",zipfile.ZIP_DEFLATED,compresslevel=9) as z:
 for name,data in sorted(files.items()):
  i=zipfile.ZipInfo(name,(2026,1,1,0,0,0));i.compress_type=zipfile.ZIP_DEFLATED
  z.writestr(i,data,compresslevel=9)
with zipfile.ZipFile(out) as z:
 assert z.testzip() is None and set(z.namelist())==set(files)
 for name,data in files.items():assert z.read(name)==data
print(f"{len(files)} checked files; {out.stat().st_size} B ZIP; SHA256 {hashlib.sha256(out.read_bytes()).hexdigest()}")
