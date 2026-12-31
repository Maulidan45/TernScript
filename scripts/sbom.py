#!/usr/bin/env python3
"""Generate a Cargo dependency inventory in CycloneDX 1.5 JSON; unsigned."""
import json,pathlib,tomllib
root=pathlib.Path(__file__).resolve().parents[1]
packages=tomllib.loads((root/"Cargo.lock").read_text())["package"]
licenses={}
for p in (root/"vendor").glob("*/Cargo.toml"):
    pkg=tomllib.loads(p.read_text()).get("package",{})
    licenses[(pkg.get("name"),pkg.get("version"))]=pkg.get("license")
ids={(p["name"],p["version"]):f'pkg:cargo/{p["name"]}@{p["version"]}' for p in packages}
components=[];dependencies=[]
for p in packages:
    ident=ids[(p["name"],p["version"])]
    c={"type":"library","bom-ref":ident,"name":p["name"],"version":p["version"],"purl":ident}
    license=licenses.get((p["name"],p["version"])) if p.get("source") else "Apache-2.0"
    if license:c["licenses"]=[{"expression":license}]
    if "checksum" in p:c["hashes"]=[{"alg":"SHA-256","content":p["checksum"]}]
    components.append(c)
    deps=[]
    for d in p.get("dependencies",[]):
        part=d.split()
        candidates=[ref for (n,v),ref in ids.items() if n==part[0] and (len(part)<2 or v==part[1])]
        if len(candidates)!=1:raise ValueError(f"ambiguous dependency {d}")
        deps.extend(candidates)
    dependencies.append({"ref":ident,"dependsOn":sorted(deps)})
bom={"bomFormat":"CycloneDX","specVersion":"1.5","version":1,"metadata":{"component":{"type":"application","name":"TernScript","version":tomllib.loads((root/"tools/cli/Cargo.toml").read_text())["package"]["version"]},"properties":[{"name":"ternscript:scope","value":"Cargo.lock inventory; system LLVM, libc, linker and Rust toolchain excluded; no vulnerability audit or signature."}]},"components":components,"dependencies":dependencies}
out=root/"docs/sbom.cdx.json";out.write_text(json.dumps(bom,indent=2)+"\n");print(f"SBOM: {len(components)} Cargo components; {len(dependencies)} dependencies records")
