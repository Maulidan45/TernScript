#!/usr/bin/env python3
"""Native scalar lists -> copyable Option<Float>/Option<Bool> -> actual Wasm HTTP."""
import pathlib,tempfile,socket,subprocess,os,json
ROOT=pathlib.Path(__file__).resolve().parents[1];CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
with tempfile.TemporaryDirectory() as d:
 p=pathlib.Path(d);backend=p/"backend";frontend=p/"frontend";backend.mkdir();frontend.mkdir()
 with socket.socket() as sock:sock.bind(("127.0.0.1",0));port=sock.getsockname()[1]
 source=backend/"main.tern";exe=backend/"server"
 source.write_text(f'''use std.http
use std.collections
fn price(id:Int)->Option<Float> {{
 assert(collections.live()==0)
 let a=collections.floats(1.25,5.5)
 return collections.try_get(a,id)
}}
fn available(id:Int)->Option<Bool> {{
 assert(collections.live()==0)
 let a=collections.bools(true,false)
 return collections.try_get(a,id)
}}
print(http.serve_routes({port},3,"GET","/price",price,"GET","/available",available))
assert(collections.live()==0)
''')
 (backend/"ternscript.toml").write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{port}"]\n')
 contract=json.loads(subprocess.check_output([CLI,"contracts",source]))
 (frontend/"contracts.json").write_text(json.dumps(contract))
 (frontend/"ternscript.toml").write_text('[permissions.api_contracts.price]\ncontract="contracts.json"\nendpoint=0\n[permissions.api_contracts.available]\ncontract="contracts.json"\nendpoint=1\n')
 f=frontend/"main.tern";wasm=frontend/"app.wasm"
 f.write_text('''use std.api
fn last(status:Int,value:Option<Bool>) {
 assert(status==0)
 match value { Some(v)=>assert(false)
 None=>print("none") }
}
fn second(status:Int,value:Option<Bool>) {
 assert(status==0)
 match value { Some(v)=>print(v)
 None=>assert(false) }
 assert(api.get("available",9,last)==0)
}
fn first(status:Int,value:Option<Float>) {
 assert(status==0)
 match value { Some(v)=>print(v)
 None=>assert(false) }
 assert(api.get("available",1,second)==0)
}
assert(api.get("price",1,first)==0)
''')
 subprocess.run([CLI,"build",source,"-o",exe],check=True)
 subprocess.run([CLI,"build",f,"--target","wasm","-o",wasm],check=True)
 js=frontend/"test.mjs"
 js.write_text(f'''import {{instantiateTern}} from {json.dumps((ROOT/"targets/wasm/tern-host.mjs").as_uri())};
import {{createContractClient}} from {json.dumps((ROOT/"targets/web/contract-client.mjs").as_uri())};
import {{readFileSync}} from "node:fs";
import assert from "node:assert/strict";
const errors=[];let out="";
const a=await instantiateTern(readFileSync({json.dumps(str(wasm))}),x=>out+=x,null,e=>errors.push(e),{{origin:"http://127.0.0.1:{port}",contract:JSON.parse(readFileSync({json.dumps(str(frontend/"contracts.json"))},"utf8")),aliases:{{price:0,available:1}},clientFactory:createContractClient}});
assert.equal(a.run(),0);
for(let i=0;i<100&&out!=="5.5\\nfalse\\nnone\\n"&&!errors.length;i++)await new Promise(r=>setTimeout(r,20));
assert.deepEqual(errors,[]);assert.equal(out,"5.5\\nfalse\\nnone\\n");a.dispose();
''')
 env={**os.environ,"TERN_ALLOW_LISTEN":f"127.0.0.1:{port}","TERN_HTTP_WORKERS":"2"}
 proc=subprocess.Popen([exe],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
 try:
  assert "listening" in proc.stderr.readline()
  subprocess.run(["node",js],check=True,timeout=12)
  out,err=proc.communicate(timeout=5)
  assert proc.returncode==0 and out=="0\n",(out,err)
 finally:
  if proc.poll() is None:proc.kill();proc.wait()
print("Actual native Float/Bool List -> typed HTTP -> compiled Wasm Option: Some(5.5), Some(false), None, no owner escapes PASS.")
