#!/usr/bin/env python3
"""Offline List UI with actual compiled Wasm + host embedded (no external assets)."""
import base64,pathlib
root=pathlib.Path(__file__).resolve().parents[1];example=root/"examples/list_ui"
wasm=(example/"app.wasm").read_bytes()
host=(root/"targets/wasm/tern-host.mjs").read_text()
html=(example/"index.html").read_text()
start=html.index('<script type="module">');end=html.index("</script>",start)+len("</script>")
data=base64.b64encode(wasm).decode()
script='<script type="module">\n'+host+'\nconst bytes=Uint8Array.from(atob("'+data+'"),c=>c.charCodeAt(0));\nconst app=await instantiateTern(bytes,console.log,document.getElementById("root"),e=>{document.getElementById("error").textContent=String(e)});\napp.run();window.addEventListener("pagehide",()=>app.dispose());\n</script>'
out=example/"standalone.html";out.write_text(html[:start]+script+html[end:])
assert base64.b64decode(data)==wasm
assert host in out.read_text()
print(f"Standalone List UI: {out.stat().st_size} bytes, embedded Wasm and host verified")
