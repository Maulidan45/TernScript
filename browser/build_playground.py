#!/usr/bin/env python3
"""Bundle actual compiler/evaluator Wasm into a single offline local HTML."""
import argparse,base64,hashlib,pathlib
p=argparse.ArgumentParser()
p.add_argument("wasm",type=pathlib.Path)
p.add_argument("output",type=pathlib.Path)
a=p.parse_args()
data=a.wasm.read_bytes()
assert data[:4]==b"\0asm"
template=(pathlib.Path(__file__).parent/"web/playground.html").read_text()
assert template.count("__WASM_BASE64__")==1
a.output.write_text(template.replace("__WASM_BASE64__",base64.b64encode(data).decode()))
print("Wasm",len(data),"HTML",a.output.stat().st_size,"SHA256",hashlib.sha256(a.output.read_bytes()).hexdigest())
