#!/usr/bin/env python3
"""List stays server-local; copyable Option<Int> result traverses actual HTTP/Wasm."""
import pathlib,tempfile,socket,subprocess,os,json
ROOT=pathlib.Path(__file__).resolve().parents[1];CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
with tempfile.TemporaryDirectory() as d:
 p=pathlib.Path(d);backend=p/"backend";frontend=p/"frontend";backend.mkdir();frontend.mkdir()
 with socket.socket() as sock:sock.bind(("127.0.0.1",0));port=sock.getsockname()[1]
 source=backend/"main.tern";exe=backend/"server"
 source.write_text(f'''use std.http
use std.collections
fn lookup(id:Int)->Option<Int> {{
 assert(collections.live()==0)
 var values=collections.list(4,8,16)
 values[0]=7
 return collections.try_get(values,id)
}}
print(http.serve_routes({port},2,"GET","/value",lookup))
assert(collections.live()==0)
''')
 (backend/"ternscript.toml").write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{port}"]\n')
 contract=json.loads(subprocess.check_output([CLI,"contracts",source]))
 (frontend/"contracts.json").write_text(json.dumps(contract))
 (frontend/"ternscript.toml").write_text('[permissions.api_contracts.lookup]\ncontract="contracts.json"\nendpoint=0\n')
 f=frontend/"main.tern";wasm=frontend/"app.wasm"
 f.write_text('''use std.api
fn second(status:Int,value:Option<Int>) {
 assert(status==0)
 match value {Some(n)=>assert(false)
 None=>print("none")}
}
fn first(status:Int,value:Option<Int>) {
 assert(status==0)
 match value {Some(n)=>print(n)
 None=>assert(false)}
 assert(api.get("lookup",9,second)==0)
}
assert(api.get("lookup",0,first)==0)
''')
 subprocess.run([CLI,"build",source,"-o",exe],check=True)
 subprocess.run([CLI,"build",f,"--target","wasm","-o",wasm],check=True)
 js=frontend/"test.mjs"
 js.write_text(f'''import {{instantiateTern}} from {json.dumps((ROOT/"targets/wasm/tern-host.mjs").as_uri())};
import {{createContractClient}} from {json.dumps((ROOT/"targets/web/contract-client.mjs").as_uri())};
import {{readFileSync}} from "node:fs";
import assert from "node:assert/strict";
const errors=[];let out="";
const a=await instantiateTern(readFileSync({json.dumps(str(wasm))}),x=>out+=x,null,e=>errors.push(e),{{origin:"http://127.0.0.1:{port}",contract:JSON.parse(readFileSync({json.dumps(str(frontend/"contracts.json"))},"utf8")),aliases:{{lookup:0}},clientFactory:createContractClient}});
assert.equal(a.run(),0);
for(let i=0;i<100&&out!=="7\\nnone\\n"&&!errors.length;i++)await new Promise(r=>setTimeout(r,20));
assert.deepEqual(errors,[]);assert.equal(out,"7\\nnone\\n");a.dispose();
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
print("Actual native List lookup -> typed HTTP Option<Int> -> Wasm match: Some(7), None and server owner cleanup PASS.")
