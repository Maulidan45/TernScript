#!/usr/bin/env python3
"""One-command real dev build/serve/stop lifecycle and grants, no source writes."""
import hashlib,http.client,json,os,pathlib,queue,signal,socket,subprocess,tempfile,threading,time
ROOT=pathlib.Path(__file__).resolve().parents[1];CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript"))
checks=0
def check(ok,detail=None):
 global checks
 assert ok,detail
 checks+=1
def port():
 with socket.socket() as s:s.bind(("127.0.0.1",0));return s.getsockname()[1]
def available(n):
 try:
  with socket.create_connection(("127.0.0.1",n),timeout=.25):return False
 except OSError:return True
def wait_closed(*ports):
 until=time.monotonic()+6
 while time.monotonic()<until:
  if all(available(p) for p in ports):return True
  time.sleep(.05)
 return False
def hashes(root):
 return {str(p.relative_to(root)):hashlib.sha256(p.read_bytes()).hexdigest() for p in root.rglob("*") if p.is_file() and not p.is_symlink()}
def request(p,path,method="GET",headers=None,body=None):
 c=http.client.HTTPConnection("127.0.0.1",p,timeout=7)
 try:
  c.request(method,path,body=body,headers=headers or {})
  r=c.getresponse();data=r.read()
  return r.status,data,dict(r.getheaders())
 finally:c.close()
def raw(p,request):
 with socket.create_connection(("127.0.0.1",p),timeout=7) as s:
  s.sendall(request.encode());return s.recv(4096)
class Session:
 def __init__(self,proj,dev,env,bounded=False):
  self.proc=subprocess.Popen([CLI,"dev",proj,"--port",str(dev)]+(["--bounded"] if bounded else []),env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True,start_new_session=True)
  self.out=[];self.err=[];self.q=queue.Queue()
  def read(stream,lines):
   for line in stream:
    lines.append(line);self.q.put(line)
  self.threads=[threading.Thread(target=read,args=(self.proc.stdout,self.out),daemon=True),threading.Thread(target=read,args=(self.proc.stderr,self.err),daemon=True)]
  for t in self.threads:t.start()
 def ready(self):
  until=time.monotonic()+20
  while time.monotonic()<until:
   try:
    line=self.q.get(timeout=.2)
    if "TernScript dev ready" in line:return
   except queue.Empty:
    if self.proc.poll() is not None:break
  raise AssertionError(("dev did not become ready",self.out,self.err))
 def stop(self,parent_only=False):
  if self.proc.poll() is None:
   if parent_only:self.proc.terminate()
   else:os.killpg(self.proc.pid,signal.SIGINT)
  try:self.proc.wait(timeout=6)
  except subprocess.TimeoutExpired:
   os.killpg(self.proc.pid,signal.SIGKILL);self.proc.wait()
  for t in self.threads:t.join(timeout=4)
 def normal(self):
  check(self.proc.wait(timeout=8)==0,(self.out,self.err))
  for t in self.threads:t.join(timeout=2)
def reject(project,dev,env,reason):
 r=subprocess.run([CLI,"dev",project,"--port",str(dev)],env=env,capture_output=True,text=True,timeout=20)
 check(r.returncode!=0 and reason in r.stdout+r.stderr,(reason,r))
with tempfile.TemporaryDirectory() as d:
 root=pathlib.Path(d);proj=root/"project";store=root/"store";store.mkdir(mode=0o700)
 backend=port();dev=port()
 while dev==backend:dev=port()
 subprocess.run([CLI,"new",proj,"--template","fullstack","--backend-port",str(backend)],check=True)
 source=proj/"server.tern";original=source.read_text()
 manifest=proj/"ternscript.toml"
 contract=proj/"ui/contracts.json"
 def refresh():contract.write_bytes(subprocess.check_output([CLI,"contracts",source]))
 check(contract.read_bytes()==subprocess.check_output([CLI,"contracts",source]))
 env={k:v for k,v in os.environ.items() if not k.startswith("TERN_")}
 env.update(TERN_ALLOW_LISTEN=f"127.0.0.1:{backend}",TERN_ALLOW_DB_STORE="notes",TERN_DB_STORE_DIR=str(store))
 # A proxy configuration must not redirect the compiler's fixed loopback connection.
 env.update(NODE_USE_ENV_PROXY="1",HTTP_PROXY="http://127.0.0.1:1",HTTPS_PROXY="http://127.0.0.1:1",ALL_PROXY="http://127.0.0.1:1",NO_PROXY="")
 origin=f"http://127.0.0.1:{dev}"
 # Authorization failures happen before backend launch.
 reject(proj,dev,{k:v for k,v in env.items() if k!="TERN_ALLOW_LISTEN"},"explicit operator grant")
 reject(proj,dev,{k:v for k,v in env.items() if k!="TERN_ALLOW_DB_STORE"},"explicit TERN_ALLOW_DB_STORE")
 reject(proj,backend,env,"ports must differ")
 old=contract.read_bytes();data=json.loads(old);data["endpoints"][0]["path"]="/wrong/{id}";contract.write_text(json.dumps(data))
 reject(proj,dev,env,"stale ui/contracts.json")
 contract.write_bytes(old)
 app=proj/"ui/app.mjs";app_bytes=app.read_bytes();app.unlink();outside=root/"private-source";outside.write_text("sentinel")
 app.symlink_to(outside)
 reject(proj,dev,env,"symlinked")
 app.unlink();app.write_bytes(app_bytes)
 style=proj/"ui/style.css";style_bytes=style.read_bytes();style.write_bytes(b"x"*(2*1024*1024+1))
 reject(proj,dev,env,"oversized dev input");style.write_bytes(style_bytes)
 manifest_bytes=manifest.read_bytes();manifest.write_bytes(manifest_bytes+b"\nnetwork_bearer=true\n")
 reject(proj,dev,env,"does not proxy bearer or TLS");manifest.write_bytes(manifest_bytes)
 check(wait_closed(backend,dev))
 # Save through actual compiled Wasm note UI, then restart, prove persisted.
 before=hashes(proj)
 s=Session(proj,dev,env)
 try:
  s.ready()
  code,html,h=request(dev,"/")
  check(code==200 and b"Persistent Notes" in html and "wasm-unsafe-eval" in h.get("Content-Security-Policy","") and "no-store"==h.get("Cache-Control"))
  check(request(dev,"/app.wasm")[0]==200 and request(dev,"/contracts.json")[1]==contract.read_bytes())
  for name in ["/server.tern","/ui/main.tern","/../server.tern","/%2e%2e/server.tern","/ternscript.toml","/etc/passwd","/backend","/notes/1?x=1","/notes/01","/notes/9223372036854775808","/notes/%31","/notes/1/extra"]:
   check(request(dev,name)[0]==404,name)
  check(request(dev,"/",headers={"Host":"evil.example"})[0]==403)
  check(request(dev,"/",headers={"Origin":"https://evil.example"})[0]==403)
  check(request(dev,"/notes/42",headers={"Sec-Fetch-Site":"cross-site"})[0]==403)
  check(request(dev,"/notes/42",headers={"Sec-Fetch-Site":"same-site"})[0]==403)
  check(request(dev,"/",headers={"Sec-Fetch-Site":"none"})[0]==200)
  check(request(dev,"/")[2].get("Cross-Origin-Resource-Policy")=="same-origin")
  check(request(dev,"/notes/42","POST",{"Content-Type":"application/json"},'{"text":"denied"}')[0]==403)
  check(request(dev,"/notes/42","POST",{"Origin":"https://evil.example","Content-Type":"application/json"},'{"text":"denied"}')[0]==403)
  check(request(dev,"/notes/42","POST",{"Origin":origin,"Content-Type":"text/plain"},"bad")[0]==400)
  check(request(dev,"/notes/42","POST",{"Origin":origin,"Content-Type":"application/json"},b"x"*16385)[0]==400)
  host=f"Host: 127.0.0.1:{dev}"
  check(raw(dev,f"GET / HTTP/1.1\r\n{host}\r\n{host}\r\n\r\n").startswith(b"HTTP/1.1 400"))
  check(raw(dev,f"POST /notes/1 HTTP/1.1\r\n{host}\r\nOrigin: {origin}\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n").startswith(b"HTTP/1.1 400"))
  with socket.create_connection(("127.0.0.1",dev),timeout=6) as slow:
   slow.sendall(b"GET / HTTP/1.1\r\n")
   tick=time.monotonic()
   check(request(dev,"/")[0]==200 and time.monotonic()-tick<1.5)
   check(slow.recv(4096)==b"" and 2<time.monotonic()-tick<5,"absolute header deadline")
  with socket.create_connection(("127.0.0.1",dev),timeout=6) as slow:
   slow.sendall(f"POST /notes/42 HTTP/1.1\r\n{host}\r\nOrigin: {origin}\r\nContent-Type: application/json\r\nContent-Length: 20\r\n\r\n{{".encode())
   tick=time.monotonic()
   check(slow.recv(4096)==b"" and 2<time.monotonic()-tick<5,"absolute body deadline")
  subprocess.run(["node",ROOT/"tests/test_dev_ui.mjs",origin,"write"],check=True,timeout=12);check(True)
  check(request(dev,"/notes/42")[0]==200)
  check(hashes(proj)==before,"dev modified source/project")
 finally:s.stop(parent_only=True)
 check(wait_closed(backend,dev),"orphan backend or proxy after CLI parent termination")
 s=Session(proj,dev,env)
 try:
  s.ready();subprocess.run(["node",ROOT/"tests/test_dev_ui.mjs",origin,"read"],check=True,timeout=12);check(True)
  check(hashes(proj)==before)
 finally:s.stop()
 check(wait_closed(backend,dev))
 # Proxy collision must stop only the newly started backend, not the other listener.
 with socket.socket() as blocker:
  blocker.bind(("127.0.0.1",0));blocker.listen()
  occupied=blocker.getsockname()[1]
  assert occupied!=backend
  reject(proj,occupied,env,"cannot bind or serve")
  check(available(backend));check(not available(occupied))
 check(wait_closed(backend,dev))
 # Default persistent mode exceeds the source's 1-connection limit
 # and waits without any traffic beyond the legacy 30-second idle timeout.
 source.write_text(original.replace(",100,",",1,"));refresh()
 for workers in ("1", "2"):
  s=Session(proj,dev,dict(env,TERN_HTTP_WORKERS=workers))
  try:
   s.ready()
   for _ in range(3):check(request(dev,"/notes/42")[0]==200)
   time.sleep(32)
   check(s.proc.poll() is None)
   check(request(dev,"/notes/42")[0]==200)
  finally:s.stop()
  check(wait_closed(backend,dev))
 # Explicit finite mode drains final proxy response and clean exit.
 s=Session(proj,dev,dict(env,TERN_HTTP_DEV_SESSION=f"127.0.0.1:{backend}"),bounded=True)
 try:
  s.ready()
  code,body,_=request(dev,"/notes/42");check(code==200 and "Unicode" in body.decode(),(code,body))
  s.normal()
 finally:s.stop()
 check(wait_closed(backend,dev))
print(f"{checks} unified dev checks passed: build/contract, actual Wasm + persistent HTTP, origin/framing, no source exposure/writes, port collision and owned process cleanup.")
