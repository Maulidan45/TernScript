#!/usr/bin/env python3
"""Static multi-route ABI: mixed native typed routes and real persistent Wasm UI."""
import pathlib,tempfile,subprocess,os,socket,json,shutil,http.client
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
checks=0
def check(ok,detail=None):
 global checks
 assert ok,detail
 checks+=1
def free():
 with socket.socket() as s:s.bind(("127.0.0.1",0));return s.getsockname()[1]
def request(port,method,path,body=None,ctype="application/json"):
 c=http.client.HTTPConnection("127.0.0.1",port,timeout=4)
 headers={"Content-Type":ctype} if body is not None else {}
 c.request(method,path,body=body,headers=headers)
 r=c.getresponse();out=(r.status,r.read(),r.getheader("Allow"),r.getheader("Content-Type"));c.close()
 return out
with tempfile.TemporaryDirectory() as d:
 p=pathlib.Path(d);port=free();f=p/"main.tern";exe=p/"server"
 prefix='''use std.http
use std.text
struct Req {x:Int,flag:Bool}
struct Reply {id:Int,x:Int,flag:Bool}
fn metric(id:Int)->Int {print("metric")\nreturn id+1}
fn deeper(id:Int)->String {print("deeper")\nreturn "nested"}
fn change(id:Int,body:Req)->Reply {print("change")\nreturn Reply(id:id,x:body.x+1,flag:body.flag)}
fn get_note(id:Int)->Text {
 assert(text.live()==0)
 print("get")
 return text.new("Halo 🌊")
}
fn set_note(id:Int,body:Text)->Text {
 assert(text.live()==1)
 print("set")
 return move(body)
}
'''
 route='''"GET","/metric",metric,"GET","/metric/deep",deeper,"POST","/change",change,"GET_TEXT","/notes",get_note,"POST_TEXT","/notes",set_note'''
 cases=[
  ("GET","/metric/7",None,200,8,None),
  ("GET","/metric/deep/3",None,200,"nested",None),
  ("POST","/change/4",b'{"x":2,"flag":true}',200,{"id":4,"x":3,"flag":True},None),
  ("GET","/notes/0",None,200,"Halo 🌊",None),
  ("POST","/notes/0",json.dumps({"text":"🌊 é \"quote\""}).encode(),200,'🌊 é "quote"',None),
  ("GET","/health",None,200,"OK",None),
  ("GET","/unknown/1",None,404,None,None),
  ("GET","/metric/deeper/3",None,404,None,None),
  ("GET","/metric/deep/-1",None,400,None,None),
  ("GET","/metric/01",None,400,None,None),
  ("GET","/metric/9223372036854775808",None,400,None,None),
  ("GET","/metric/",None,400,None,None),
  ("GET","/change/4",None,405,None,"POST"),
  ("POST","/metric/7",b'{}',405,None,"GET"),
  ("PUT","/notes/1",None,405,None,"GET, POST"),
  ("PUT","/health",None,405,None,"GET"),
  ("POST","/notes/1",br'{"text":"x\u0000"}',400,None,None),
  ("POST","/notes/1",b'{"text":"x","text":"y"}',400,None,None),
  ("POST","/change/1",b'{"x":3,"x":4,"flag":true}',400,None,None),
  ("POST","/change/1",b'{"x":3.0,"flag":true}',400,None,None),
  ("POST","/notes/1",b'{"text":"x","extra":true}',400,None,None),
  ("POST","/notes/1",b'{"text":"'+b'a'*16384+b'"}',413,None,None),
  ("POST","/notes/1",b'{"text":"x"}',415,None,None),
  ("GET","/notes/1",b'{}',400,None,None),
 ]
 n=len(cases)+1
 source=prefix+f'\nprint(http.serve_routes({port},{n},{route}))\nassert(text.live()==0)\n'
 f.write_text(source);(p/"ternscript.toml").write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{port}"]\n')
 contracts=json.loads(subprocess.check_output([CLI,"contracts",f]))["endpoints"]
 check([(x["method"],x["path"]) for x in contracts]==[("GET","/metric/{id}"),("GET","/metric/deep/{id}"),("POST","/change/{id}"),("GET","/notes/{id}"),("POST","/notes/{id}")],contracts)
 check(all(x["port"]==port for x in contracts))
 check(contracts[4]["requestBody"]["required"]==["text"])
 subprocess.run([CLI,"build",f,"-o",exe],check=True)
 env={k:v for k,v in os.environ.items() if k!="TERN_ALLOW_LISTEN"}
 denied=subprocess.run([exe],env=env,capture_output=True,text=True,timeout=3)
 check(denied.returncode==0 and denied.stdout=="77\n",denied)
 env["TERN_ALLOW_LISTEN"]=f"127.0.0.1:{port}"
 proc=subprocess.Popen([exe],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
 try:
  assert "listening" in proc.stderr.readline()
  for method,path,body,status,value,allow in cases:
   ctype="text/plain" if status==415 else "application/json"
   code,b,a,ct=request(port,method,path,body,ctype)
   check(code==status and a==allow,(method,path,status,value,allow,code,b,a))
   if status==200:
    check((b.decode() if path=="/health" else json.loads(b))==value,(b,value))
  with socket.create_connection(("127.0.0.1",port),timeout=3) as raw:
   raw.sendall(b"POST /notes/1 HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\n\r\n")
   check(raw.recv(4096).startswith(b"HTTP/1.1 411"))
  out,err=proc.communicate(timeout=4)
  check(proc.returncode==0 and out=="metric\ndeeper\nchange\nget\nset\n0\n",(out,err))
 finally:
  if proc.poll() is None:proc.kill();proc.wait()
 # Invalid modes, paths, signatures, duplicates, callbacks, nested listeners.
 for expr,error in [
  ('"GET","/a",metric,"GET_TEXT","/a",get_note',"TERN-E0230"),
  ('"BAD","/a",metric',"TERN-E0230"),
  ('"GET","/a/../b",metric',"TERN-E0230"),
  ('"GET","/health",metric',"TERN-E0230"),
  ('"GET","/a/",metric',"TERN-E0230"),
  ('"GET","/a",change',"TERN-E0204"),
  ('"POST_TEXT","/a",change',"TERN-E0201"),
  ('"POST","/a",set_note',"TERN-E0230"),
  ('"GET","/a",get_note',"TERN-E0230"),
  ('"GET","/a",metric,"GET"',"TERN-E0204"),
  (','.join(f'"GET","/x{i}",metric' for i in range(17)),"TERN-E0204"),
 ]:
  f.write_text(prefix+f'\nprint(http.serve_routes({port},1,{expr}))')
  r=subprocess.run([CLI,"check",f],capture_output=True,text=True)
  check(r.returncode!=0 and error in r.stdout+r.stderr,(expr,r))
 f.write_text(prefix+f'\nfn nested(id:Int)->Int=http.serve_routes({port},1,"GET","/b",metric)\nprint(http.serve_routes({port},1,"GET","/a",nested))')
 r=subprocess.run([CLI,"check",f],capture_output=True,text=True)
 check(r.returncode!=0 and "TERN-E0230" in r.stderr,r)
 # Dynamic port: compiler allowlist denies even if operator grant differs.
 f.write_text(prefix+f'\nlet other={port+1 if port<65535 else port-1}\nprint(http.serve_routes(other,1,"GET","/metric",metric))')
 subprocess.run([CLI,"build",f,"-o",exe],check=True)
 env["TERN_ALLOW_LISTEN"]=f'127.0.0.1:{port+1 if port<65535 else port-1}'
 r=subprocess.run([exe],capture_output=True,text=True,env=env,timeout=3)
 check(r.returncode==0 and r.stdout=="77\n",r)
# Real Wasm full-stack GET/POST same backend instance, then backend restart.
with tempfile.TemporaryDirectory() as d:
 p=pathlib.Path(d);project=p/"notes";shutil.copytree(ROOT/"examples/persistent_notes",project)
 ui=project/"ui";backend,proxyport=free(),free()
 while proxyport==backend:proxyport=free()
 (project/"ternscript.toml").write_text(f'[permissions]\ndatabase_store="notes"\nnetwork_listen=["127.0.0.1:{backend}"]\n')
 store=p/"store";store.mkdir(mode=0o700)
 src=project/"server.tern";original=src.read_text().replace("8097",str(backend))
 src.write_text(original.replace(",100,",",3,"))
 contract=ui/"contracts.json";contract.write_bytes(subprocess.check_output([CLI,"contracts",src]))
 ends=json.loads(contract.read_text())["endpoints"]
 check([(x["method"],x["path"]) for x in ends]==[("POST","/notes/{id}"),("GET","/notes/{id}"),("GET","/version/{id}")])
 wasm=ui/"app.wasm";subprocess.run([CLI,"build",ui/"main.tern","--target","wasm","-o",wasm],check=True)
 env={**os.environ,"TERN_ALLOW_DB_STORE":"notes","TERN_DB_STORE_DIR":str(store),"TERN_ALLOW_LISTEN":f"127.0.0.1:{backend}"}
 for mode,limit in [("duplex",3),("read",1)]:
  src.write_text(original.replace(",100,",f",{limit},"))
  exe=project/"server";subprocess.run([CLI,"build",src,"-o",exe],check=True)
  srv=subprocess.Popen([exe],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
  proxy=None
  try:
   assert "listening" in srv.stderr.readline()
   proxy=subprocess.Popen(["node",project/"dev.mjs",str(proxyport),str(backend)],stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
   assert "local development origin" in proxy.stdout.readline()
   subprocess.run(["node",ROOT/"tests/test_api_text.mjs",f"http://127.0.0.1:{proxyport}",wasm,contract,mode],check=True,timeout=22)
   out,err=srv.communicate(timeout=4)
   check(srv.returncode==0 and out=="0\n",(out,err))
  finally:
   if proxy:
    proxy.terminate()
    try:proxy.wait(timeout=2)
    except subprocess.TimeoutExpired:proxy.kill();proxy.wait()
   if srv.poll() is None:srv.kill();srv.wait()
print(f"{checks} mixed static route-table, method dispatch, bounds/permissions and full-stack persistence checks passed")
