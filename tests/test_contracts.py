#!/usr/bin/env python3
"""Real native JSON contracts: typed schemas, bounded HTTP parsing, POST and serialization."""
import pathlib, subprocess, tempfile, os, socket, time, json, http.client
from contextlib import contextmanager
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
checks=0
def check(cond,detail=None):
 global checks
 assert cond,detail
 checks+=1
def free_port():
 with socket.socket() as sock:
  sock.bind(("127.0.0.1",0));return sock.getsockname()[1]
@contextmanager
def server(src,method="serve_json",profile="release",n=1,manifest=True,db=False):
 port=free_port()
 with tempfile.TemporaryDirectory() as d:
  p=pathlib.Path(d);file=p/"main.tern";exe=p/"server"
  file.write_text('use std.http\n'+src+f'\nprint(http.{method}({port},"/items",handle,{n}))\n')
  (p/"ternscript.toml").write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{port}"]\ndatabase_memory={str(db).lower()}\n')
  schema=subprocess.run([CLI,"contracts",file],capture_output=True,text=True)
  assert schema.returncode==0,(src,schema.stdout,schema.stderr)
  contract=json.loads(schema.stdout)
  assert contract["endpoints"][0]["path"]=="/items/{id}",contract
  subprocess.run([CLI,"build",file,"--profile",profile,"-o",exe],check=True,stdout=subprocess.DEVNULL)
  env=os.environ.copy()
  env.pop("TERN_ALLOW_LISTEN",None);env.pop("TERN_ALLOW_DB",None)
  denied=subprocess.run([exe],env=env,capture_output=True,text=True,timeout=3)
  assert denied.stdout=="77\n" and "TERN-R0104" in denied.stderr,denied
  env["TERN_ALLOW_LISTEN"]=f"127.0.0.1:{port}"
  if db:env["TERN_ALLOW_DB"]="memory"
  proc=subprocess.Popen([exe],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
  try:
   line=proc.stderr.readline()
   assert "typed JSON listening" in line,line
   yield port,contract,proc
   out,err=proc.communicate(timeout=5)
   assert proc.returncode==0 and out=="0\n",(out,err)
  finally:
   if proc.poll() is None:proc.kill();proc.wait()
def request(port,path="/items/42",method="GET",body=None,ctype="application/json"):
 h=http.client.HTTPConnection("127.0.0.1",port,timeout=5)
 headers={"Content-Type":ctype} if body is not None else {}
 h.request(method,path,body=body,headers=headers)
 r=h.getresponse();data=r.read();out=(r.status,data,r.getheader("Content-Type"),r.getheader("X-Content-Type-Options"))
 h.close();return out
def raw(port,payload,delay=False):
 with socket.create_connection(("127.0.0.1",port),timeout=5) as s:
  start=time.monotonic();s.sendall(payload);out=b""
  while True:
   try:b=s.recv(4096)
   except ConnectionResetError:break
   if not b:break
   out+=b
  return int(out.split(b" ")[1]),time.monotonic()-start,out
def get_json(port,path="/items/42"):
 status,body,ctype,nosniff=request(port,path)
 check(status==200 and ctype=="application/json" and nosniff=="nosniff",(status,body,ctype))
 return json.loads(body)
src='''struct Reply {
 id:Int
 name:String
 ready:Bool
 price:Float
}
fn handle(id:Int)->Reply=Reply(id:id,name:"Halo 🌊 \\"quote\\" \\\\ \\t \\n",ready:true,price:1.25)
'''
for profile in ["debug","release","size"]:
 with server(src,profile=profile,n=4) as (port,contract,proc):
  expect={"id":42,"name":'Halo 🌊 "quote" \\ \t \n',"ready":True,"price":1.25}
  check(get_json(port)==expect)
  check(get_json(port,"/items/9223372036854775807")["id"]==9223372036854775807)
  check(request(port,"/items/01")[0]==400)
  check(request(port,"/health")[:2]==(200,b"OK"))
  schema=contract["endpoints"][0]["response"]
  check(schema["required"]==["id","name","ready","price"] and schema["additionalProperties"] is False)
for source,expected,typ in [
 ('fn handle(id:Int)->Array<Int,3> =[id,2,3]',[42,2,3],"array"),
 ('fn handle(id:Int)->Array<String,2> =["a","🌊"]',["a","🌊"],"array"),
 ('fn handle(id:Int)->Bool=id>0',True,"boolean"),
 ('fn handle(id:Int)->String="value"',"value","string"),
 ('fn handle(id:Int)->Float=1.25',1.25,"number"),
 ('fn handle(id:Int)->Int=id',42,"integer"),
]:
 with server(source) as (port,c,p):
  check(get_json(port)==expected)
  check(c["endpoints"][0]["response"]["type"]==typ)
with server('fn handle(id:Int)->Option<String>{if id==0{return None()}\nreturn Some("🌊")}',n=2) as (port,c,p):
 check(get_json(port,"/items/0") is None)
 check(get_json(port)=="🌊")
 check("anyOf" in c["endpoints"][0]["response"])
with server('fn handle(id:Int)->Result<Int,String>{if id==0{return Err("invalid")}\nreturn Ok(id)}',n=2) as (port,c,p):
 check(get_json(port,"/items/0")=={"err":"invalid"})
 check(get_json(port)=={"ok":42})
 check("oneOf" in c["endpoints"][0]["response"])
with server('fn handle(id:Int)->Float=1.0/0.0') as (port,c,p):
 check(request(port)[0]==500)
# Oversized escaping and raw values never exceed writer budget.
with server('fn handle(id:Int)->String="'+("x"*65536)+'"') as (port,c,p):
 check(request(port)[0]==500)
post='''struct Input { quantity:Int
 weight:Float
 active:Bool }
struct Output { id:Int
 quantity:Int
 weight:Float
 active:Bool
 label:String }
fn handle(id:Int,body:Input)->Output=Output(id:id,quantity:body.quantity+1,weight:body.weight*2.0,active:body.active,label:"ok")
'''
with server(post,method="serve_json_post",n=15) as (port,c,p):
 valid='{"quantity":4,"weight":2.5,"active":true}'
 def send(body,ctype="application/json"):return request(port,method="POST",body=body,ctype=ctype)
 status,b,ct,_=send(valid);check(status==200 and json.loads(b)=={"id":42,"quantity":5,"weight":5.0,"active":True,"label":"ok"})
 check(c["endpoints"][0]["method"]=="POST" and c["endpoints"][0]["requestBody"]["required"]==["quantity","weight","active"])
 for body in ['{"quantity":4,"weight":2.5,"active":true,"quantity":3}','{"quantity":4.0,"weight":2.5,"active":true}','{"quantity":4,"weight":2.5,"active":1}','{"quantity":4,"weight":2.5}','{"quantity":4,"weight":2.5,"active":true,"extra":1}','[]','{','{"quantity":9223372036854775808,"weight":2.5,"active":true}']:
  check(send(body)[0]==400,body)
 check(send(valid,"text/plain")[0]==415)
 check(request(port)[0]==405)
 check(request(port,"/missing/1","POST",valid)[0]==404)
 check(request(port,"/items/9223372036854775808","POST",valid)[0]==400)
 check(request(port,"/health")[:2]==(200,b"OK"))
 check(send(valid,"application/json; charset=utf-8")[0]==200)
# Malformed framing and deadlines. No body draining or huge allocation on rejection.
with server(post,method="serve_json_post",n=9) as (port,c,p):
 base=b"POST /items/42 HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\n"
 for payload,status in [
  (base+b"Content-Length: 999999999999999999999999\r\n\r\n",413),
  (base+b"Content-Length: 999999999\r\n\r\n",413),
  (base+b"Content-Length: 2\r\nContent-Length: 3\r\n\r\n",400),
  (base+b"Transfer-Encoding: chunked\r\n\r\n",400),
  (base+b"Expect: 100-continue\r\nContent-Length: 2\r\n\r\n",400),
  (base+b"\r\n",411),
  (base+b"X-Fill: "+b"x"*9000,431),
 ]:
  got,elapsed,msg=raw(port,payload);check(got==status and elapsed<2,(got,elapsed,msg[:100]))
 got,elapsed,msg=raw(port,base+b"Content-Length: 20\r\n\r\n{}")
 check(got==408 and 2.5<elapsed<4.5,(got,elapsed))
 valid='{"quantity":1,"weight":1,"active":false}'
 check(request(port,method="POST",body=valid)[0]==200)
# Combined runtimes and lexical Text owners inside a callback.
with server('''use std.db
use std.text
fn handle(id:Int)->Int {
 let t=text.new("Hello")
 let c=text.clone(t)
 assert(text.bytes(c)==5)
 return db.query("SELECT 42")+id
}''',db=True,n=2) as (port,c,p):
 check(get_json(port)==84);check(get_json(port)==84)
# Compile-negative contract and permission proofs.
bad=[
 ('fn inner()->Int=http.serve(8088,"x",1)\nfn handle(i:Int)->Int=inner()','serve_json','"/x"',"TERN-E0230"),
 ('fn handle(i:Bool)->Int=1','serve_json','"/x"',"TERN-E0201"),
 ('fn handle(i:Int){}','serve_json','"/x"',"TERN-E0201"),
 ('fn handle(i:Int)->Owned<Int> =own(i)','serve_json','"/x"',"TERN-E0230"),
 ('use std.text\nfn handle(i:Int)->Text=text.new("x")','serve_json','"/x"',"TERN-E0230"),
 ('fn handle(i:Int)->Response=http.json_int(200,i)','serve_json','"/x"',"TERN-E0230"),
 ('fn handle(i:Int)->Int=i','serve_json','"/x/../a"',"TERN-E0230"),
 ('fn handle(i:Int)->Int=i','serve_json','"/a%20b"',"TERN-E0230"),
 ('fn handle(i:Int)->Int=i\nlet path="/x"','serve_json','path',"TERN-E0230"),
 ('fn handle(i:Int,b:Int)->Int=i+b','serve_json_post','"/x"',"TERN-E0230"),
 ('struct Input {name:String}\nfn handle(i:Int,b:Input)->Int=i','serve_json_post','"/x"',"TERN-E0230"),
 ('fn handle(i:Int)->Int=i','serve_json_post','"/x"',"TERN-E0204"),
 ('use std.task\nfn handle(i:Int)->Int=i\nasync fn a(){print(http.serve_json(8088,"/x",handle,1))}\nfn start()->Int=task.run(a)','serve_json','"/x"',"TERN-E0220"),
]
for src,method,path,error in bad:
 with tempfile.TemporaryDirectory() as d:
  p=pathlib.Path(d);f=p/"main.tern";f.write_text('use std.http\n'+src+f'\nprint(http.{method}(8088,{path},handle,1))')
  (p/"ternscript.toml").write_text('[permissions]\nnetwork_listen=["127.0.0.1:8088"]\ntask_schedule=true\n')
  r=subprocess.run([CLI,"check",f,"--format","json"],capture_output=True,text=True)
  check(r.returncode!=0 and error in r.stdout+r.stderr,(src,r.stdout,r.stderr))
# Legacy routes share bounded transport.
port=free_port()
with tempfile.TemporaryDirectory() as d:
 p=pathlib.Path(d);src=p/"main.tern";exe=p/"server"
 src.write_text(f'use std.http\nprint(http.serve({port},"hello",2))')
 (p/"ternscript.toml").write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{port}"]\n')
 subprocess.run([CLI,"build",src,"-o",exe],check=True,stdout=subprocess.DEVNULL)
 proc=subprocess.Popen([exe],env={**os.environ,"TERN_ALLOW_LISTEN":f"127.0.0.1:{port}"},stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
 try:
  assert "listening" in proc.stderr.readline()
  got,t,msg=raw(port,b"POST / HTTP/1.1\r\nHost: localhost\r\nContent-Length: 999999999\r\n\r\n")
  check(got==413 and t<2,(got,t))
  check(request(port,"/")[:2]==(200,b"hello"))
  out,err=proc.communicate(timeout=5)
  assert proc.returncode==0 and out=="0\n",(out,err)
 finally:
  if proc.poll() is None:proc.kill();proc.wait()
print(f"{checks} typed HTTP/JSON contract and bounded legacy transport checks passed")
