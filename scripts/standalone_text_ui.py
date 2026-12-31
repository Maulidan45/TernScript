#!/usr/bin/env python3
import base64,pathlib
root=pathlib.Path(__file__).resolve().parents[1]
example=root/"examples/text_ui"
wasm=(example/"app.wasm").read_bytes()
host=(root/"targets/wasm/tern-host.mjs").read_text()
html=(example/"index.html").read_text()
begin=html.index('<script type="module">')
end=html.index("</script>",begin)+len("</script>")
data=base64.b64encode(wasm).decode()
script='<script type="module">\n'+host+'\nconst root=document.getElementById("root");\nconst bytes=Uint8Array.from(atob("'+data+'"),c=>c.charCodeAt(0));\nconst app=await instantiateTern(bytes,console.log,root,console.error);\napp.run();window.addEventListener("pagehide",()=>app.dispose());\n</script>'
out=example/"standalone.html";out.write_text(html[:begin]+script+html[end:])
assert base64.b64decode(data)==wasm
print(f"Standalone Text UI: {out.name}, {out.stat().st_size} bytes")
