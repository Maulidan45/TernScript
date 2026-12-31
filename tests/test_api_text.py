#!/usr/bin/env python3
"""Actual Wasm Text API, local same-origin proxy, persistent native backend, and mixed ABI."""
import pathlib,tempfile,subprocess,os,socket,json,shutil
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
checks=0
def check(ok,detail=None):
 global checks
 assert ok,detail
 checks+=1
def port():
 with socket.socket() as s:s.bind(("127.0.0.1",0));return s.getsockname()[1]
def run(*args):
 return subprocess.run(args,capture_output=True,text=True,timeout=30)
with tempfile.TemporaryDirectory() as d:
 base=pathlib.Path(d);project=base/"notes";shutil.copytree(ROOT/"examples/persistent_notes",project)
 ui=project/"ui";backend,origin=port(),port()
 while origin==backend:origin=port()
 (project/"ternscript.toml").write_text(f'[permissions]\ndatabase_store="notes"\nnetwork_listen=["127.0.0.1:{backend}"]\n')
 store=base/"store";store.mkdir(mode=0o700)
 exes=[];endpoints=[]
 for name,limit in [("main.tern",2),("read.tern",1)]:
  src=project/name;src.write_text(src.read_text().replace("8097",str(backend)).replace(",100)",f",{limit})"))
  exe=project/(name+".bin")
  subprocess.run([CLI,"build",src,"-o",exe],check=True)
  schema=json.loads(subprocess.check_output([CLI,"contracts",src]))
  endpoints.extend(schema["endpoints"]);exes.append(exe)
 contract=ui/"contracts.json";actual={"schemaVersion":1,"endpoints":endpoints};contract.write_text(json.dumps(actual))
 f=ui/"main.tern";wasm=ui/"app.wasm"
 subprocess.run([CLI,"build",f,"--target","wasm","-o",wasm],check=True)
 ctx=json.loads(subprocess.check_output([CLI,"context",f,"--target","wasm"]))
 sites=ctx["client_api"]["sites"]
 check(ctx["client_api"]["schemaVersion"]==3 and {s["transport"] for s in sites}=={"text"} and all(s["requestWords"]==s["responseWords"]==0 for s in sites),sites)
 check("memory.text" in ctx["effects"]["required"] and "network.contract" in ctx["effects"]["required"])
 # Strict source contract validation; ownership misuse and wrong transport.
 manifest=(ui/"ternscript.toml").read_text();original=f.read_text()
 basecode='use std.text\nuse std.api\nfn done(status:Int,v:Text){text.print(v)}\n'
 badcases=[
  (basecode+'print(api.get("read",1,done))',"TERN-E0250"),
  (basecode+'print(api.get_text("write",1,done))',"TERN-E0250"),
  (basecode+'print(api.get_text("missing",1,done))',"TERN-E0250"),
  ('use std.api\nfn done(status:Int,v:String){}\nprint(api.get_text("read",1,done))',"TERN-E0201"),
  (basecode+'print(api.post_text("write",1,"x",done))',"TERN-E0211"),
  (basecode+'print(api.post_text("write",1,text.new("x"),done))',"TERN-E0211"),
  (basecode+'let t=text.new("x")\nlet u=move(t)\nprint(api.post_text("write",1,t,done))',"TERN-E0212"),
  (basecode+'var t=text.new("x")\nborrow t as r {print(api.post_text("write",1,t,done))}',"TERN-E0212"),
  (basecode+'fn consume(t:Text)->Int=text.bytes(t)\nlet t=text.new("x")\nprint(api.post_text("write",consume(move(t)),t,done))',"TERN-E0212"),
  (basecode+'let t=text.new("x")\nprint(api.post("write",1,t,done))',"TERN-E0250"),
 ]
 for code,error in badcases:
  f.write_text(code);r=run(CLI,"check",f,"--target","wasm")
  check(r.returncode!=0 and error in r.stdout+r.stderr,(code,r))
 f.write_text(original)
 (ui/"ternscript.toml").write_text("[permissions]\nui_dom=true\n")
 r=run(CLI,"check",f,"--target","wasm");check(r.returncode!=0 and "TERN-E0403" in r.stderr,r)
 (ui/"ternscript.toml").write_text(manifest)
 # Mismatched schema is not made equivalent by Text source type.
 bad=json.loads(contract.read_text());bad["endpoints"][0]["requestBody"]["properties"]["text"]["type"]="integer"
 contract.write_text(json.dumps(bad));r=run(CLI,"check",f,"--target","wasm");check(r.returncode!=0 and "TERN-E0250" in r.stderr,r)
 contract.write_text(json.dumps(actual))
 env={**os.environ,"TERN_ALLOW_DB_STORE":"notes","TERN_DB_STORE_DIR":str(store),"TERN_ALLOW_LISTEN":f"127.0.0.1:{backend}"}
 for mode,exe in zip(("write","read"),exes):
  srv=subprocess.Popen([exe],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
  proxy=None
  try:
   assert "listening" in srv.stderr.readline()
   proxy=subprocess.Popen(["node",project/"dev.mjs",str(origin),str(backend)],stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
   assert "local development origin" in proxy.stdout.readline()
   subprocess.run(["node",ROOT/"tests/test_api_text.mjs",f"http://127.0.0.1:{origin}",wasm,contract,mode],check=True,timeout=20)
   out,err=srv.communicate(timeout=4);check(srv.returncode==0 and out=="0\n",(out,err))
  finally:
   if proxy:
    proxy.terminate()
    try:proxy.wait(timeout=2)
    except subprocess.TimeoutExpired:proxy.kill();proxy.wait()
   if srv.poll() is None:srv.kill();srv.wait()
 # Mixed words and Text in one Wasm instance; actual callbacks both execute.
 integer={"expression":0,"method":"GET","path":"/metric/{id}","port":backend,"handler":"metric","pathParameters":{"id":{"type":"integer","minimum":0,"maximum":9223372036854775807}},"requestBody":None,"response":{"type":"integer","minimum":-9223372036854775808,"maximum":9223372036854775807,"x-tern-integer-bits":64},"status":200}
 actual["endpoints"].append(integer);contract.write_text(json.dumps(actual))
 (ui/"ternscript.toml").write_text(manifest+'[permissions.api_contracts.metric]\ncontract="contracts.json"\nendpoint=2\n')
 f.write_text('''use std.api
use std.text
fn words(status:Int,value:Int) {
 assert(text.live()==0)
 assert(status==0)
 print(value)
}
fn letters(status:Int,value:Text) {
 assert(text.live()==1)
 assert(status==0)
 text.print(value)
}
fn send() {
 let text_value=text.new("snapshot 🌊")
 borrow text_value as loan_value {
  assert(api.post_text("write",42,loan_value,letters)==0)
 }
 assert(text.live()==1)
}
send()
assert(text.live()==0)
assert(api.get("metric",42,words)==0)
''')
 subprocess.run([CLI,"build",f,"--target","wasm","-o",wasm],check=True)
 ctx=json.loads(subprocess.check_output([CLI,"context",f,"--target","wasm"]))
 check({s["transport"] for s in ctx["client_api"]["sites"]}=={"text","words"})
 script=ui/"mixed.mjs"
 script.write_text(f"""import {{instantiateTern}} from {json.dumps((ROOT/"targets/wasm/tern-host.mjs").as_uri())};
import {{createContractClient}} from {json.dumps((ROOT/"targets/web/contract-client.mjs").as_uri())};
import {{readFileSync}} from "node:fs";
import {{strict as assert}} from "node:assert";
const bytes=readFileSync({json.dumps(str(wasm))}),contract=JSON.parse(readFileSync({json.dumps(str(contract))},"utf8"));
let out="",errors=[];
const fetchImpl=async(url,options)=>{{if(url.pathname==="/notes/42"){{assert.deepEqual(JSON.parse(options.body),{{text:"snapshot 🌊"}});return new Response('"snapshot 🌊"',{{headers:{{"Content-Type":"application/json"}}}})}}return new Response("42",{{headers:{{"Content-Type":"application/json"}}}})}};
const app=await instantiateTern(bytes,v=>out+=v,null,e=>errors.push(e),{{origin:"http://127.0.0.1:9999",contract,aliases:{{write:0,read:1,metric:2}},clientFactory:createContractClient,fetchImpl}});
app.run();for(let i=0;i<100&&!out.includes("42");i++)await new Promise(r=>setTimeout(r,10));
assert.deepEqual(out.trim().split("\\n").sort(),["42","snapshot 🌊"].sort());assert.deepEqual(errors,[]);app.dispose();
""")
 subprocess.run(["node",script],check=True,timeout=10);check(True)
print(f"{checks} dedicated Wasm Text API/contract/mixed ABI checks passed; real persistent notes full-stack roundtrip also passed")
