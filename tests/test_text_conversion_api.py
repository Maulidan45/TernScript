#!/usr/bin/env python3
"""Real parsed Text Option<Int/Bool> from native typed HTTP to Wasm callbacks."""
import pathlib,tempfile,socket,subprocess,os,json
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
with tempfile.TemporaryDirectory() as d:
 p=pathlib.Path(d);backend=p/"backend";frontend=p/"frontend";backend.mkdir();frontend.mkdir()
 with socket.socket() as sock:sock.bind(("127.0.0.1",0));port=sock.getsockname()[1]
 source=backend/"main.tern";exe=backend/"server"
 source.write_text(f'''use std.http
use std.text
fn number(id:Int)->Option<Int> {{
 assert(text.live()==0)
 if id==42 {{
  let t=text.from_int(id)
  return text.parse_int(t)
 }}
 let bad=text.new("01")
 return text.parse_int(bad)
}}
fn available(id:Int)->Option<Bool> {{
 assert(text.live()==0)
 if id<2 {{
  let t=text.from_bool(id==0)
  return text.parse_bool(t)
 }}
 let bad=text.new("False")
 return text.parse_bool(bad)
}}
print(http.serve_routes({port},5,"GET","/number",number,"GET","/available",available))
assert(text.live()==0)
''')
 (backend/"ternscript.toml").write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{port}"]\n')
 contract=json.loads(subprocess.check_output([CLI,"contracts",source]))
 (frontend/"contracts.json").write_text(json.dumps(contract))
 (frontend/"ternscript.toml").write_text('[permissions.api_contracts.number]\ncontract="contracts.json"\nendpoint=0\n[permissions.api_contracts.available]\ncontract="contracts.json"\nendpoint=1\n')
 f=frontend/"main.tern";wasm=frontend/"app.wasm"
 f.write_text('''use std.api
use std.text
fn last(status:Int,value:Option<Bool>) {
 assert(status==0)
 match value { Some(v)=>assert(false)
 None=>print("none") }
}
fn bool_false(status:Int,value:Option<Bool>) {
 assert(status==0)
 match value { Some(v)=>{let t=text.from_bool(v)
 text.print(t)}
 None=>assert(false) }
 assert(api.get("available",9,last)==0)
}
fn bool_true(status:Int,value:Option<Bool>) {
 assert(status==0)
 match value { Some(v)=>{assert(text.live()==0)
 let t=text.from_bool(v)
 text.print(t)}
 None=>assert(false) }
 assert(api.get("available",1,bool_false)==0)
}
fn absent(status:Int,value:Option<Int>) {
 assert(status==0)
 match value { Some(v)=>assert(false)
 None=>print("none") }
 assert(api.get("available",0,bool_true)==0)
}
fn first(status:Int,value:Option<Int>) {
 assert(status==0)
 match value { Some(v)=>{let t=text.from_int(v)
 text.print(t)}
 None=>assert(false) }
 assert(api.get("number",1,absent)==0)
}
assert(api.get("number",42,first)==0)
''')
 subprocess.run([CLI,"build",source,"-o",exe],check=True)
 subprocess.run([CLI,"build",f,"--target","wasm","-o",wasm],check=True)
 js=frontend/"test.mjs"
 js.write_text(f'''import {{instantiateTern}} from {json.dumps((ROOT/"targets/wasm/tern-host.mjs").as_uri())};
import {{createContractClient}} from {json.dumps((ROOT/"targets/web/contract-client.mjs").as_uri())};
import {{readFileSync}} from "node:fs";
import assert from "node:assert/strict";
const errors=[];let out="";
const a=await instantiateTern(readFileSync({json.dumps(str(wasm))}),x=>out+=x,null,e=>errors.push(e),{{origin:"http://127.0.0.1:{port}",contract:JSON.parse(readFileSync({json.dumps(str(frontend/"contracts.json"))},"utf8")),aliases:{{number:0,available:1}},clientFactory:createContractClient}});
assert.equal(a.run(),0);
for(let i=0;i<100&&out!=="42\\nnone\\ntrue\\nfalse\\nnone\\n"&&!errors.length;i++)await new Promise(r=>setTimeout(r,20));
assert.deepEqual(errors,[]);assert.equal(out,"42\\nnone\\ntrue\\nfalse\\nnone\\n");a.dispose();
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
print("PASS 5 actual native Text parse Option<Int/Bool> HTTP -> Wasm callback values, no owner escapes")
