#!/usr/bin/env python3
"""Direct bounded nested copyable type trees: real native LLVM, Wasm, HTTP."""
import json, os, pathlib, socket, subprocess, tempfile, http.client
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript"))
HOST=ROOT/"targets/wasm/run.mjs"
N=0
def check(v,why=None):
 global N
 assert v,why
 N+=1
def run(args,ok=True,env=None):
 r=subprocess.run(list(map(str,args)),text=True,capture_output=True,env=env,timeout=35)
 if ok:assert r.returncode==0,(args,r.stdout,r.stderr)
 return r
def diff(p,source,want,profiles=("debug","release","size")):
 f=p/"main.tern";f.write_text(source)
 for profile in profiles:
  native=run([CLI,"run",f,"--profile",profile])
  wasm=p/"app.wasm";run([CLI,"build",f,"--target","wasm","--profile",profile,"-o",wasm])
  w=run(["node",HOST,wasm])
  check(native.stdout==w.stdout==want,(native,w,want))
def bad(p,source,err):
 f=p/"main.tern";f.write_text(source)
 r=run([CLI,"check",f,"--format","json"],False)
 check(r.returncode!=0 and err in r.stdout+r.stderr,(source,r))
with tempfile.TemporaryDirectory() as d:
 p=pathlib.Path(d)
 diff(p,(ROOT/"examples/nested_types/main.tern").read_text(),"2\n99\n20\n7\n0\n2\n0\npresent but empty\n")
 diff(p,'''fn wrap(x)=Some(x)
let x=wrap([4,5])
match x {
 Some(a)=>print(a[1])
 None=>print(0)
}
let y=[Some(3),None()]
match y[0] {
 Some(n)=>print(n)
 None=>print(0)
}
match y[1] {
 Some(n)=>print(n)
 None=>print(-1)
}
''',"5\n3\n-1\n")
 diff(p,'''let x:Result<Array<Option<Int>,2>,Array<Int,0>> = Ok([None(),Some(9)])
match x {
 Ok(a)=>{
   match a[0] {
     Some(n)=>print(n)
     None=>print(-1)
   }
   match a[1] {
     Some(n)=>print(n)
     None=>print(-1)
   }
 }
 Err(a)=>print(len(a))
}
let r:Option<Option<Int>> = None()
match r {
 Some(a)=>print(1)
 None=>print(2)
}
''',"-1\n9\n2\n")
 # Distinct nominal types with identical shapes; record IDs inside nested
 # packed tree remapped as part of local module load.
 for module,value in (("alpha",17),("beta",29)):
  (p/f"{module}.tern").write_text(f'''struct Cell {{value:Int}}
pub fn make()->Option<Array<Cell,2>> = Some([Cell(value:{value}),Cell(value:{value+1})])
pub fn extract(x:Option<Array<Cell,2>>)->Int {{
 match x {{
  Some(a)=>return a[1].value
  None=>return -1
 }}
}}
''')
 diff(p,"use alpha\nuse beta\nprint(alpha.extract(alpha.make()))\nprint(beta.extract(beta.make()))\n","18\n30\n")
 f=p/"main.tern"
 f.write_text("use alpha\nuse beta\nprint(alpha.extract(beta.make()))")
 r=run([CLI,"check",f,"--format","json"],False);check(r.returncode!=0 and "TERN-E0201" in r.stdout+r.stderr,r)
 f.write_text("use alpha\nuse beta\nprint(alpha.extract(alpha.make()))\nprint(beta.extract(beta.make()))\n")
 for output in ("first","second"):
  run([CLI,"build",f,"--profile","size","-o",p/output])
 check((p/"first").read_bytes()==(p/"second").read_bytes())
 # Existing layout guards, noncopyable payloads, type mismatch, inference cycles.
 for code,err in [
  ("let a:Array<Array<Int,2>,2> = [[1,2],[3]]","TERN-E0201"),
  ("let a:Option<Result<Int,Bool>> = Some(Ok(true))","TERN-E0201"),
  ("let a:Option<Array<Int,2>> = Some([1,2,3])","TERN-E0201"),
  ("let a=Some(own(5))","TERN-E0201"),
  ("use std.text\nlet a=text.new(\"x\")\nlet b=Some(move(a))","TERN-E0201"),
  ("use std.collections\nlet a=collections.list(1)\nlet b=[Some(move(a))]","TERN-E0201"),
  ("fn f(a:Option<Array<Text,2>>)->Int=0","TERN-E0200"),
  ("fn f(a:Result<Option<Ref<List<Int>>>,Int>)->Int=0","TERN-E0200"),
  ("struct A { a:Option<Array<A,0>> }","TERN-E0260"),
  ("fn f(x:Array<Array<Int,1024>,9>)->Int=0","TERN-E0260"),
  ("fn f(x:Array<Array<Array<Int,0>,1024>,1024>)->Int=0","TERN-E0260"),
  ("fn f(x:Option<"+"Array<"*5+"Int"+",1>"*5+">)->Int=0","TERN-E0200"),
  ("fn f(x:"+"Option<"*40+"Int"+">"*40+")->Int=0","TERN-E0260"),
  ("fn f(x){ f(Some(x)) }\nf(1)","TERN-E0201"),
  ("fn f(x){ f([x]) }\nf(1)","TERN-E0201"),
  ("fn f(x){ f(Ok(x)) }\nf(1)","TERN-E0201"),
 ]:bad(p,code,err)
 # Retry recursive inferred graph check without a concrete argument.
 bad(p,"fn f(x){ f(Some(x)) }","TERN-E0201")
 # Ambiguous JSON null must not conflate Some(None) and None.
 port=8123
 (p/"ternscript.toml").write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{port}"]\n')
 bad(p,f'use std.http\nfn f(id:Int)->Option<Option<Int>> = Some(None())\nprint(http.serve_json({port},"/x",f,1))',"ambiguous in JSON")
 bad(p,f'use std.http\nstruct Packet {{x:Option<Option<Int>>}}\nfn f(id:Int,p:Packet)->Int=id\nprint(http.serve_json_post({port},"/x",f,1))',"POST body requires numeric/bool")
 # A concrete local typed HTTP echo exercising unambiguous direct nesting.
 with socket.socket() as sock:sock.bind(("127.0.0.1",0));port=sock.getsockname()[1]
 (p/"ternscript.toml").write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{port}"]\n')
 src=f'''use std.http
struct Packet {{matrix:Array<Array<Int,2>,2>, selected:Option<Array<Int,3>>, outcome:Result<Option<Int>,Array<Bool,2>>, empty:Array<Array<Int,0>,2>}}
fn echo(id:Int,body:Packet)->Packet {{
 print("handled")
 return body
}}
print(http.serve_json_post({port},"/nested",echo,8))
'''
 f.write_text(src)
 exe=p/"server";run([CLI,"build",f,"--profile","size","-o",exe])
 contract_doc=run([CLI,"contracts",f]).stdout
 contract=json.loads(contract_doc)["endpoints"][0]
 ui=p/"ui";ui.mkdir()
 (ui/"contracts.json").write_text(contract_doc)
 (ui/"ternscript.toml").write_text('[permissions.api_contracts.nested]\ncontract="contracts.json"\nendpoint=0\n')
 front=ui/"main.tern";front.write_text("""use std.api
struct Packet {matrix:Array<Array<Int,2>,2>, selected:Option<Array<Int,3>>, outcome:Result<Option<Int>,Array<Bool,2>>, empty:Array<Array<Int,0>,2>}
fn second(status:Int,p:Packet) {
 assert(status==0)
 match p.selected {
  Some(a)=>print(a[2])
  None=>print(-1)
 }
 match p.outcome {
  Ok(x)=>print(false)
  Err(a)=>print(a[0])
 }
}
fn first(status:Int,p:Packet) {
 assert(status==0)
 print(p.matrix[1][1])
 match p.selected {
  Some(a)=>print(a[0])
  None=>print("none")
 }
 match p.outcome {
  Ok(x)=>{
    match x {
      Some(v)=>print(v)
      None=>print("empty")
    }
  }
  Err(a)=>print(false)
 }
 print(len(p.empty))
 let r=Packet(matrix:[[5,6],[7,8]],selected:Some([10,20,30]),outcome:Err([true,false]),empty:[[],[]])
 print(api.post("nested",2,r,second))
}
let request=Packet(matrix:[[1,2],[3,4]],selected:None(),outcome:Ok(None()),empty:[[],[]])
print(api.post("nested",1,request,first))
""")
 wasm=ui/"app.wasm";run([CLI,"build",front,"--target","wasm","--profile","size","-o",wasm])
 context=json.loads(run([CLI,"context",front,"--target","wasm"]).stdout)
 site=context["client_api"]["sites"][0]
 check(site["requestWords"]==13 and site["responseWords"]==13,site)
 check(contract["requestBody"]["properties"]["matrix"]["items"]["items"]["type"]=="integer")
 check(contract["requestBody"]["properties"]["selected"]["anyOf"][0]["maxItems"]==3)
 check(contract["requestBody"]["properties"]["outcome"]["oneOf"][0]["properties"]["ok"]["anyOf"][1]["type"]=="null")
 proc=subprocess.Popen([exe],env={**os.environ,"TERN_ALLOW_LISTEN":f"127.0.0.1:{port}"},stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
 try:
  check("listening" in proc.stderr.readline())
  def post(body):
   c=http.client.HTTPConnection("127.0.0.1",port,timeout=4)
   try:
    c.request("POST","/nested/7",json.dumps(body),{"Content-Type":"application/json"})
    r=c.getresponse();return r.status,r.read()
   finally:c.close()
  valid={"matrix":[[-2**63,2**63-1],[3,4]],"selected":[1,2,3],"outcome":{"ok":None},"empty":[[],[]]}
  for body in [valid,{**valid,"outcome":{"err":[True,False]},"selected":None},{**valid,"outcome":{"ok":0}}]:
   status,data=post(body);check(status==200 and json.loads(data)==body,(status,data))
  for body in [{**valid,"matrix":[[1,2],[3]]},{**valid,"selected":[1]},{**valid,"outcome":{"ok":1,"err":[True,False]}}]:
   status,data=post(body);check(status==400,(status,data))
  js=run(["node",ROOT/"tests/test_nested_types_wire.mjs",wasm,ui/"contracts.json",f"http://127.0.0.1:{port}"])
  check("metadata tamper rejected" in js.stdout,js)
  out,err=proc.communicate(timeout=5);check(proc.returncode==0 and out=="handled\n"*5+"0\n",(out,err))
 finally:
  if proc.poll() is None:proc.kill();proc.wait()
print(f"{N} actual nested type, native/Wasm, inference, recursion, budget, modules and HTTP checks PASS")
