#!/usr/bin/env python3
"""Actual compiled Wasm list microbenchmark; measures only synchronous app.run."""
import pathlib,tempfile,subprocess,json
root=pathlib.Path(__file__).resolve().parents[1];cli=root/"target/release/ternscript"
with tempfile.TemporaryDirectory() as d:
 p=pathlib.Path(d);f=p/"main.tern";wasm=p/"list.wasm"
 f.write_text('''use std.collections
var values=collections.list()
for i in 0..100000 {collections.push(values,i)}
var total=0
for i in 0..100000 {total+=collections.get(values,i)}
assert(collections.len(values)==100000)
assert(total==4999950000)
collections.clear(values)
assert(collections.len(values)==0)
''')
 subprocess.run([cli,"build",f,"--target","wasm","--profile","size","-o",wasm],check=True,capture_output=True)
 js=p/"run.mjs";js.write_text(f'''import {{instantiateTern}} from {json.dumps((root/"targets/wasm/tern-host.mjs").as_uri())};
import {{readFileSync}} from "node:fs";
const bytes=readFileSync(process.argv[2]),samples=[];
for(let i=0;i<33;i++){{
 const app=await instantiateTern(bytes,()=>{{}});
 const start=performance.now();
 if(app.run()!==0)throw Error("failed benchmark");
 const elapsed=performance.now()-start;app.dispose();if(i>=3)samples.push(elapsed)
}}
samples.sort((a,b)=>a-b);
console.log(JSON.stringify({{scope:"Node actual Wasm size profile; 100000 pushes and indexed reads, checked sum and clear; app.run only (excludes compile, instantiate, Node startup and dispose)",wasm_bytes:bytes.length,samples:samples.length,median_ms:Number(((samples[14]+samples[15])/2).toFixed(3)),p95_ms:Number(samples[28].toFixed(3))}},null,2));''')
 print(subprocess.check_output(["node",js,wasm],text=True).strip())
