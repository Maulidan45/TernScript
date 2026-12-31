#!/usr/bin/env python3
"""Small deploy-only example ZIP. No source, toolchain, Tailwind CLI, database or server."""
import hashlib,pathlib,stat,sys,zipfile
root=pathlib.Path(__file__).resolve().parents[1]
example=root/"examples/tailwind_counter"
dest=pathlib.Path(sys.argv[1]).resolve()
assert not dest.exists() and not dest.is_relative_to(root)
names=["index.html","style.css","app.mjs","tern-host.mjs","app.wasm","TAILWIND-LICENSE.txt"]
files={n:(example/n).read_bytes() for n in names}
assert files["app.wasm"][:4]==b"\0asm"
assert files["tern-host.mjs"]==(root/"targets/wasm/tern-host.mjs").read_bytes()
assert hashlib.sha256(files["style.css"]).hexdigest()=="a41236e54e19c4c3489385e47633fdf9566b23688cd2a937668518ab4ebc3940"
files["LICENSE-TERNSCRIPT.txt"]=(root/"LICENSE").read_bytes()
files["README.txt"]=b"""TernScript + Tailwind CSS static counter demo (alpha.43)
Extract and serve index.html and assets over HTTP using any static web server.
For local testing, from this extracted folder:
    python3 -m http.server 8090 --bind 127.0.0.1
Then visit http://127.0.0.1:8090/
No Python, Node, Rust, Tailwind compiler or database needs to be installed
on a static hosting service. Python command is just one optional local
server. Browser needs WebAssembly support. No CDN or external requests.
Actual TernScript source and build instructions in full release:
examples/tailwind_counter/main.tern and README.md.
Production hosting should use a same-origin CSP permitting self scripts,
Wasm evaluation and self styles, as in the real browser test.
"""
files["SHA256SUMS"]=("\n".join(f"{hashlib.sha256(v).hexdigest()}  {k}" for k,v in sorted(files.items()))+"\n").encode()
with zipfile.ZipFile(dest,"x",zipfile.ZIP_DEFLATED,compresslevel=9) as z:
    for name,data in sorted(files.items()):
        i=zipfile.ZipInfo(name,date_time=(2026,1,1,0,0,0));i.create_system=3
        i.external_attr=(stat.S_IFREG|0o644)<<16;i.compress_type=zipfile.ZIP_DEFLATED
        z.writestr(i,data,compresslevel=9)
with zipfile.ZipFile(dest) as z:
    assert z.testzip() is None and set(z.namelist())==set(files)
    assert all(z.read(n)==v for n,v in files.items())
print(f"Tailwind static demo: {dest.stat().st_size} ZIP bytes, {sum(map(len,files.values()))} unpacked bytes; SHA256 {hashlib.sha256(dest.read_bytes()).hexdigest()}")
