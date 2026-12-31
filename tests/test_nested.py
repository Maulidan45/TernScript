#!/usr/bin/env python3
"""Real LLVM native/Wasm nested aggregate and JSON schema verification."""
import pathlib,tempfile,subprocess,json,os,socket,http.client
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve();HOST=ROOT/"targets/wasm/run.mjs"
count=0
def check(cond,detail=None):
 global count
 assert cond,detail
 count+=1
def run(args,success=True):
 r=subprocess.run(list(map(str,args)),capture_output=True,text=True,timeout=40)
 if success:assert r.returncode==0,(args,r.stdout,r.stderr)
 return r
def diff(code,expected,profile,trap=False):
 with tempfile.TemporaryDirectory() as d:
  p=pathlib.Path(d);src=p/"main.tern";wasm=p/"app.wasm";src.write_text(code)
  run([CLI,"build",src,"--target","wasm","--profile",profile,"-o",wasm])
  n=run([CLI,"run",src,"--profile",profile],not trap)
  w=run(["node",HOST,wasm],not trap)
  if trap:check(n.returncode==71 and w.returncode!=0 and "TERN-R0002" in w.stderr and n.stdout==expected==w.stdout,(n,w))
  else:check(n.stdout==w.stdout==expected,(n,w,expected))
src=(ROOT/"examples/nested/main.tern").read_text()
for profile in ["debug","release","size"]:
 diff(src,"42\n99\n3\n8\n",profile)
 diff('''struct Pair { x:Int,y:Int }
fn pass(a:Array<Pair,2>)->Array<Pair,2>{
 var b=a
 b[1].x=123
 return b
}
let a=[Pair(x:1,y:2),Pair(x:3,y:4)]
let b=pass(a)
for p in b{print(p.x)}
print(a[1].x)
let r:Result<Pair,Pair> = Err(Pair(x:5,y:6))
match r {Ok(p)=>print(p.x)
 Err(e)=>print(e.y)}
''',"1\n123\n3\n6\n",profile)
 diff('''struct Outer {child:Inner, records:Array<Inner,2>, opt:Option<Inner>}
struct Inner {value:Int}
fn idx()->Int{print("index")
return 1}
fn rhs()->Int{print("rhs")
return 88}
var a=Outer(child:Inner(value:1),records:[Inner(value:2),Inner(value:3)],opt:None())
a.records[idx()].value=rhs()
a.child=Inner(value:9)
print(a.records[1].value)
print(a.child.value)
''',"index\nrhs\n88\n9\n",profile)
 diff('''struct Inner { n:Int }
struct Outer { elements:Array<Inner,2> }
fn rhs()->Int {print("must not run")
return 5}
var x=Outer(elements:[Inner(n:1),Inner(n:2)])
print("before")
x.elements[2].n=rhs()
''',"before\n",profile,True)
 diff('''struct E { data:Array<Int,0> }
let a:Array<E,0> = []
let x=E(data:[])
print(len(a))
print(len(x.data))
''',"0\n0\n",profile)
# Actual module remapping and nominal identities through explicit pub signatures.
with tempfile.TemporaryDirectory() as d:
 p=pathlib.Path(d)
 for n,m in [("alpha",1),("beta",2)]:
  (p/(n+".tern")).write_text(f'''struct Cell {{n:Int}}
struct Boxed {{rows:Array<Cell,2>,maybe:Option<Cell>}}
pub fn make(x:Int)->Boxed=Boxed(rows:[Cell(n:x),Cell(n:{m})],maybe:Some(Cell(n:{m})))
pub fn extract(x:Boxed)->Int=x.rows[1].n
''')
 main=p/"main.tern";main.write_text('use alpha\nuse beta\nlet a=alpha.make(5)\nlet b=beta.make(6)\nprint(alpha.extract(a))\nprint(beta.extract(b))\nprint(a.rows[0].n)\nprint(b.rows[0].n)')
 for profile in ["debug","release","size"]:
  n=run([CLI,"run",main,"--profile",profile])
  wasm=p/"mod.wasm";run([CLI,"build",main,"--target","wasm","--profile",profile,"-o",wasm])
  w=run(["node",HOST,wasm]);check(n.stdout==w.stdout=="1\n2\n5\n6\n",(n,w))
 main.write_text('use alpha\nuse beta\nprint(alpha.extract(beta.make(0)))')
 r=run([CLI,"check",main,"--format","json"],False);check(r.returncode!=0 and "TERN-E0201" in r.stdout,r)
# Typed layout/nominal/ownership escapes rejected before LLVM.
def bad(code,err):
 with tempfile.TemporaryDirectory() as d:
  p=pathlib.Path(d);src=p/"main.tern";src.write_text(code)
  r=run([CLI,"check",src,"--format","json"],False)
  check(r.returncode!=0 and err in r.stdout+r.stderr,(code,r))
for code,err in [
 ('struct A { b:B }\nstruct B { a:A }',"TERN-E0260"),
 ('struct A { x:Array<A,0> }',"TERN-E0260"),
 ('struct A { x:Option<A> }',"TERN-E0260"),
 ('struct A { x:Result<A,Int> }',"TERN-E0260"),
 ('struct A { x:Array<Int,1024> }\nstruct B { x:Array<A,9> }',"TERN-E0260"),
 ('struct A { x:Array<Int,1024> }\nlet a:Array<A,9> = []',"TERN-E0201"),
 ('struct A { z:Array<Int,0> }\nstruct B { a:Array<A,1024> }\nstruct C { b:Array<B,4> }',"TERN-E0260"),
 ('struct A { x:Text }',"TERN-E0200"),
 ('struct A { x:Owned<Int> }',"TERN-E0200"),
 ('struct A { x:Response }',"TERN-E0200"),
 ('struct A { x:Unit }',"TERN-E0200"),
 ('struct A { x:Array<Owned,2> }',"TERN-E0200"),
 ('struct A { x:Int }\nstruct B { x:Int }\nstruct C { a:A }\nlet x=C(a:B(x:1))',"TERN-E0201"),
 ('struct A { x:Int }\nstruct B { x:Int }\nlet a=[A(x:1),B(x:2)]',"TERN-E0201"),
 ('struct A { x:Int }\nstruct B { x:Int }\nlet a:Option<A> = Some(B(x:2))',"TERN-E0201"),
 ('struct A { x:Int }\nstruct B { x:Int }\nlet a:Result<A,String> = Ok(B(x:2))',"TERN-E0201"),
 ('struct A { x:Int }\nstruct C { a:Array<A,2> }\nvar c=C(a:[A(x:1),A(x:2)])\nc.a=[A(x:1)]',"TERN-E0201"),
 ('struct A { x:Int }\nstruct C { a:A }\nlet c=C(a:A(x:1))\nc.a.x=4',"TERN-E0206"),
 ('struct A { x:Int }\nvar a=[A(x:1)]\na[true].x=9',"TERN-E0201"),
 ('struct A { x:Int }\nvar a=[A(x:1)]\na[0].x="bad"',"TERN-E0201"),
 ('struct A { x:Int }\nvar a=[A(x:1)]\na[0].missing=2',"TERN-E0202"),
 ('use std.text\nlet a=text.new("x")\nlet b=[move(a)]',"TERN-E0201"),
 ('let a=own(3)\nlet b=Some(move(a))',"TERN-E0201"),
 ('fn f(a){let b=[a]\nf(b)}\nf(1)',"TERN-E0201"),
 ('struct A { x:Int }\nstruct C { a:Array<A,1> }\nlet c=C(a:[A(x:1)])\nprint(c.a)',"TERN-E0201"),
 ]:bad(code,err)
depth="\n".join(f"struct R{i} {{ child:R{i+1} }}" for i in range(13))+"\nstruct R13 { value:Int }";bad(depth,"TERN-E0260")
# Array layout produced in function/annotations checked separately from records.
big='struct A { x:Array<Int,1024> }\nfn f(a:Array<A,9>)->Int=len(a)'
bad(big,"TERN-E0260")
# Explicit stack-slot budget (codegen gate) prevents huge value frames.
with tempfile.TemporaryDirectory() as d:
 p=pathlib.Path(d);src=p/"main.tern"
 src.write_text("fn huge(a:Array<Int,1024>)->Int {\n"+"\n".join(f"let x{i}=a" for i in range(33))+"\nreturn x32[0]\n}")
 r=run([CLI,"ir",src,"--format","json"],False)
 check(r.returncode!=0 and "TERN-E0260" in r.stdout+r.stderr and "stack slot" in r.stdout+r.stderr,r)
# Real typed GET nested JSON. API request/host ABI stays flat and fails closed.
with tempfile.TemporaryDirectory() as d:
 p=pathlib.Path(d);src=p/"main.tern";exe=p/"server"
 with socket.socket() as s:s.bind(("127.0.0.1",0));port=s.getsockname()[1]
 src.write_text(f'''use std.http
struct Point {{ x:Int,y:Int }}
struct Row {{ point:Point, samples:Array<Int,2>, optional:Option<Point> }}
struct Packet {{ rows:Array<Row,2>, result:Result<Point,String> }}
fn handler(id:Int)->Packet {{
 if id==0{{return Packet(rows:[Row(point:Point(x:1,y:2),samples:[1,2],optional:None()),Row(point:Point(x:3,y:4),samples:[3,4],optional:Some(Point(x:5,y:6)))],result:Err("none"))}}
 return Packet(rows:[Row(point:Point(x:id,y:2),samples:[1,2],optional:None()),Row(point:Point(x:3,y:4),samples:[3,4],optional:Some(Point(x:5,y:6)))],result:Ok(Point(x:7,y:8)))
}}
print(http.serve_json({port},"/packet",handler,2))''')
 (p/"ternscript.toml").write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{port}"]\n')
 contract=json.loads(run([CLI,"contracts",src]).stdout)
 schema=contract["endpoints"][0]["response"]
 check(schema["properties"]["rows"]["items"]["properties"]["point"]["properties"]["x"]["type"]=="integer")
 check(schema["properties"]["rows"]["items"]["properties"]["optional"]["anyOf"][0]["type"]=="object")
 check(schema["properties"]["result"]["oneOf"][0]["properties"]["ok"]["type"]=="object")
 run([CLI,"build",src,"-o",exe])
 live=subprocess.Popen([exe],env={**os.environ,"TERN_ALLOW_LISTEN":f"127.0.0.1:{port}"},stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
 try:
  assert "listening" in live.stderr.readline()
  for id in [42,0]:
   c=http.client.HTTPConnection("127.0.0.1",port,timeout=3);c.request("GET",f"/packet/{id}");r=c.getresponse();body=json.loads(r.read());c.close()
   check(r.status==200 and body["rows"][0]["point"]["x"]==(id or 1) and body["rows"][0]["optional"] is None and body["rows"][1]["optional"]=={"x":5,"y":6})
   check(body["result"]==({"ok":{"x":7,"y":8}} if id else {"err":"none"}))
  out,err=live.communicate(timeout=4);assert live.returncode==0 and out=="0\n",(out,err)
 finally:
  if live.poll() is None:live.kill();live.wait()
bad('use std.http\nstruct Point {x:String}\nstruct Req {p:Point}\nfn f(id:Int,body:Req)->Int=id\nprint(http.serve_json_post(8099,"/x",f,1))',"TERN-E0230")
bad('use std.api\nstruct Point {x:String}\nstruct Res {point:Point}\nfn done(s:Int,v:Res){}\nprint(api.get("x",1,done))',"TERN-E0250")
print(f"{count} nested aggregate native/Wasm, nominal type, layout, mutation and real JSON checks passed")
