#!/usr/bin/env python3
"""Real TLS principal authorization, stable named scopes, user quotas, SQLite isolation."""
import pathlib,tempfile,subprocess,os,ssl,http.client,socket,json,secrets,time,concurrent.futures
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
checks=0
def check(ok,detail=None):
 global checks
 assert ok,detail
 checks+=1
def cmd(args,ok=True,env=None,timeout=25):
 r=subprocess.run(list(map(str,args)),capture_output=True,text=True,env=env,timeout=timeout)
 if ok: assert r.returncode==0,(r.args,r.returncode,r.stdout,r.stderr)
 return r
def free():
 with socket.socket() as s:s.bind(("127.0.0.1",0));return s.getsockname()[1]
def certkey(directory):
 cert=directory/"cert.pem";key=directory/"key.pem"
 cmd(["openssl","req","-x509","-newkey","ec","-pkeyopt","ec_paramgen_curve:prime256v1","-nodes","-days","1","-subj","/CN=localhost","-addext","subjectAltName=DNS:localhost,IP:127.0.0.1","-keyout",key,"-out",cert])
 key.chmod(0o600);cert.chmod(0o600);return cert,key
with tempfile.TemporaryDirectory() as d:
 root=pathlib.Path(d);private=root/"tls";private.mkdir(mode=0o700)
 authdir=root/"auth";authdir.mkdir(mode=0o700)
 store=root/"data";store.mkdir(mode=0o700)
 cert,key=certkey(private)
 file=authdir/"users";a,b,c,wrong=[secrets.token_hex(32) for _ in range(4)]
 full="GET:/identity,POST:/write,GET:/count,GET:/profile,POST:/memo"
 read="GET:/identity,GET:/count,GET:/profile"
 A=7; B=9223372036854775807
 contents=f"{A} {a} {full}\n{B} {b} {read}\n9 {c} -\n"
 file.write_text(contents);file.chmod(0o600)
 port=free();f=root/"main.tern";exe=root/"server";manifest_file=root/"ternscript.toml"
 original=(ROOT/"examples/scoped_users/main.tern").read_text().replace("8140",str(port))
 manifest=(ROOT/"examples/scoped_users/ternscript.toml").read_text().replace("8140",str(port))
 manifest_file.write_text(manifest)
 f.write_text(original)
 contracts=json.loads(cmd([CLI,"contracts",f]).stdout)
 eps=contracts["endpoints"];check(len(eps)==5)
 check(all(e["authentication"]=="bearer" and e["transport"]=="https" and e["principal"]=="server" and e["scope"]==e["method"]+":"+e["path"].removesuffix("/{id}") for e in eps))
 ctx=json.loads(cmd([CLI,"context",f]).stdout);check(ctx["effects"]["network_users"] and {"network.tls","network.auth"}<=set(ctx["effects"]["required"]))
 check(all(t not in json.dumps(contracts)+json.dumps(ctx) for t in (a,b,c,wrong)))
 def bad_source(src,code,extra=()):
  f.write_text(src);r=cmd([CLI,"check",f,"--format","json",*extra],False);check(r.returncode!=0 and code in r.stdout+r.stderr,(src,r))
 for grant in ("network_bearer","network_tls","network_users"):
  manifest_file.write_text(manifest.replace(grant+"=true",grant+"=false"));bad_source(original,"TERN-E0403")
 manifest_file.write_text(manifest)
 bad_source(original,"TERN-E0402",("--target","wasm"))
 bad_source(original.replace("fn identity(user:Int, id:Int)","fn identity(user:Bool, id:Int)"),"TERN-E0201")
 bad_source(original.replace("fn identity(user:Int, id:Int)->Identity = Identity(user:user,path:id)","fn identity(id:Int)->Identity = Identity(user:0,path:id)"),"TERN-E0204")
 bad_source(original.replace("http.serve_routes_tls_users("+str(port),"http.serve_routes_tls_users("+str(port)+"+0"),"TERN-E0230")
 bad_source(original.replace('"GET_TEXT","/profile"','"GET_HYDRATE","/profile"'),"TERN-E0230")
 bad_source(original.replace("http.serve_routes_tls_users","http.serve_routes_tls_auth"),"TERN-E0204")
 bad_source(original.replace("Identity(user:user,path:id)","Identity(user:http.serve_routes_tls_users("+str(port)+",1,\"GET\",\"/identity\",identity),path:id)",1),"TERN-E0230")
 f.write_text(original)
 r=cmd([CLI,"dev",f],False);check(r.returncode!=0 and ("TLS" in r.stderr or "dev" in r.stderr))
 # Browser contract cannot directly call private bearer endpoints.
 ui=root/"ui";ui.mkdir();(ui/"main.tern").write_text('use std.api\nstruct Identity {user:Int,path:Int}\nfn done(s:Int,v:Identity){}\nprint(api.get("private",1,done))')
 (ui/"contracts.json").write_text(json.dumps(contracts))
 (ui/"ternscript.toml").write_text('[permissions.api_contracts.private]\ncontract="contracts.json"\nendpoint=0\n')
 r=cmd([CLI,"check",ui/"main.tern","--target","wasm"],False);check(r.returncode!=0 and "operator bearer endpoint" in r.stderr,r)
 def build(count,src=None):
  f.write_text((src or original).replace(",100,",f",{count},"))
  cmd([CLI,"build",f,"--profile","size","-o",exe])
  check(all(t.encode() not in exe.read_bytes() for t in (a,b,c,wrong)))
 build(1)
 env={k:v for k,v in os.environ.items() if not k.startswith("TERN_HTTP_") and not k.startswith("TERN_ALLOW_") and k!="TERN_DB_STORE_DIR"}
 env.update(TERN_ALLOW_LISTEN=f"127.0.0.1:{port}",TERN_ALLOW_USERS="loopback",TERN_HTTP_USERS_FILE=str(file),TERN_HTTP_TLS_CERT_FILE=str(cert),TERN_HTTP_TLS_KEY_FILE=str(key),TERN_ALLOW_DB_STORE="users",TERN_DB_STORE_DIR=str(store),TERN_HTTP_ACCESS_LOG="1")
 def bad(changes=None,status=77):
  e=env.copy()
  for k,v in (changes or {}).items():
   if v is None: e.pop(k,None)
   else: e[k]=str(v)
  r=cmd([exe],False,e,timeout=4)
  check(r.returncode==0 and r.stdout==f"{status}\n" and "listening" not in r.stderr,(r.returncode,r.stdout,r.stderr))
  check(all(t not in r.stdout+r.stderr for t in (a,b,c,wrong)))
 for name in ("TERN_HTTP_USERS_FILE","TERN_ALLOW_USERS","TERN_HTTP_TLS_CERT_FILE","TERN_HTTP_TLS_KEY_FILE","TERN_ALLOW_LISTEN"):bad({name:None})
 bad({"TERN_HTTP_USERS_FILE":"relative"});bad({"TERN_ALLOW_USERS":"any"});bad({"TERN_HTTP_USERS_FILE":authdir/"missing"})
 file.chmod(0o644);bad();file.chmod(0o600)
 authdir.chmod(0o755);bad();authdir.chmod(0o700)
 link=authdir/"link";link.symlink_to(file);bad({"TERN_HTTP_USERS_FILE":link});link.unlink()
 link=root/"auth-link";link.symlink_to(authdir,target_is_directory=True);bad({"TERN_HTTP_USERS_FILE":link/"users"});link.unlink()
 hard=authdir/"hard";os.link(file,hard);bad();hard.unlink()
 fifo=authdir/"fifo";os.mkfifo(fifo,0o600);bad({"TERN_HTTP_USERS_FILE":fifo});fifo.unlink()
 for value in [
  "", "\n",f"0 {a} {full}",f"-1 {a} {full}",f"01 {a} {full}",f"9223372036854775808 {a} {full}",
  f"7 {a[:-1]} {full}",f"7 {a.upper()} {full}",f"7 {'z'*64} {full}",f"7  {a} {full}",
  f"7 {a} GET:/unknown",f"7 {a} GET:/health",f"7 {a} GET:/identity,GET:/identity",f"7 {a} GET:/identity,",
  f"7 {a} - extra", f"7 {a} -\r\n", f"7 {a} -\n\n", f"7 {a} -\n7 {b} -",f"7 {a} -\n8 {a} -",
  "\n".join(f"{i+1} {secrets.token_hex(32)} -" for i in range(65)), "x"*(160*1024+1),
 ]:
  file.write_text(value);bad()
 file.write_text(contents)
 for v in ("0","01","10001","-1","1.5"," 2"):
  bad({"TERN_HTTP_USER_RATE_PER_SEC":v},64)
 bad({"TERN_HTTP_USER_RATE_BURST":"1"},64)
 bad({"TERN_HTTP_USER_RATE_PER_SEC":"1","TERN_HTTP_USER_RATE_BURST":"0"},64)
 context=ssl.create_default_context(cafile=str(cert))
 ctx12=ssl.create_default_context(cafile=str(cert));ctx12.minimum_version=ctx12.maximum_version=ssl.TLSVersion.TLSv1_2
 ctx13=ssl.create_default_context(cafile=str(cert));ctx13.minimum_version=ctx13.maximum_version=ssl.TLSVersion.TLSv1_3
 def request(method,path,token=None,body=None,extras=None,sslctx=context):
  conn=http.client.HTTPSConnection("localhost",port,context=sslctx,timeout=6)
  headers={} if extras is None else extras.copy()
  if token is not None:headers["Authorization"]="Bearer "+token
  if body is not None:headers["Content-Type"]="application/json"
  conn.request(method,path,body=body,headers=headers)
  r=conn.getresponse();res=(r.status,r.read(),r.getheader("WWW-Authenticate"));conn.close();return res
 def raw(text,status):
  with socket.create_connection(("127.0.0.1",port),timeout=4) as sock:
   with context.wrap_socket(sock,server_hostname="localhost") as sec:
    start=time.monotonic();sec.sendall(text.encode());res=sec.recv(8192)
    check(res.startswith(f"HTTP/1.1 {status}".encode()) and time.monotonic()-start<1.5,status)
 def expect(method,path,token,status,want=None,body=None,extras=None,sslctx=context):
  code,data,challenge=request(method,path,token,body,extras,sslctx)
  check(code==status and (challenge=="Bearer" if status==401 else challenge is None),(method,path,status,code))
  if want is not None:check((data.decode() if path=="/health" else json.loads(data))==want,(path,data))
  check(all(t.encode() not in data for t in (a,b,c,wrong)))
 def start(changes=None):
  e=env|(changes or {})
  proc=subprocess.Popen([exe],env=e,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
  line=proc.stderr.readline();check("listening" in line and all(t not in line for t in (a,b,c,wrong)),line)
  return proc
 def finish(proc,count):
  out,err=proc.communicate(timeout=12)
  check(proc.returncode==0 and out=="0\n" and all(t not in out+err for t in (a,b,c,wrong)),(proc.returncode,out))
  logs=[json.loads(l) for l in err.splitlines() if l.startswith("{")]
  check(len(logs)==count and all(x["protected"] and "principal" not in x and "token" not in x for x in logs),len(logs))
 try:
  # 16 serial requests, including bodyless denial before Content-Length reads.
  build(16)
  proc=start()
  expect("GET","/health",None,401)
  expect("GET","/identity/2",wrong,401)
  expect("GET","/health",c,200,"OK")
  expect("GET","/identity/2",c,403)
  expect("GET","/identity/2",a,200,{"user":A,"path":2},extras={"X-User-ID":str(B)},sslctx=ctx13)
  expect("GET","/identity/2",b,200,{"user":B,"path":2},sslctx=ctx12)
  expect("POST","/write/5",b,403,body=b'{"claimed":7}')
  expect("POST","/write/5",a,200,{"user":A,"path":5},body=json.dumps({"claimed":B}).encode())
  expect("GET","/count/0",a,200,1)
  expect("GET","/count/0",b,200,0)
  expect("GET","/profile/0",b,200,str(B))
  expect("POST","/memo/1",a,200,"Hi 🌊",body='{"text":"Hi 🌊"}'.encode())
  raw(f"POST /memo/1 HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {b}\r\nContent-Length: 16000\r\nContent-Type: application/json\r\n\r\n",403)
  raw("POST /memo/1 HTTP/1.1\r\nHost: localhost\r\nContent-Length: 16000\r\nContent-Type: application/json\r\n\r\n",401)
  raw(f"GET /health HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {a}\r\nAuthorization: Bearer {b}\r\n\r\n",400)
  expect("GET","/identity/01",a,400)
  finish(proc,16)
  # Reordered table must preserve named capability scopes. Concurrent clients
  # see only their own exact identities, and B cannot write.
  rows=original.splitlines()
  line=next(l for l in rows if "serve_routes_tls_users" in l)
  reordered=original.replace(line,f'print(http.serve_routes_tls_users({port},100,"GET_TEXT","/profile",profile,"GET","/count",count,"GET","/identity",identity,"POST_TEXT","/memo",memo,"POST","/write",write_note))')
  build(26,reordered)
  proc=start({"TERN_HTTP_WORKERS":"4","TERN_HTTP_USER_RATE_PER_SEC":"1000"})
  def worker(i):
   tok=a if i%2==0 else b;uid=A if i%2==0 else B
   code,data,_=request("GET",f"/identity/{i}",tok)
   return code==200 and json.loads(data)=={"user":uid,"path":i}
  with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
   check(all(pool.map(worker,range(24))))
  expect("POST","/write/5",b,403,body=b'{"claimed":7}')
  expect("GET","/count/0",b,200,0)
  finish(proc,26)
  # Per-user buckets: A consumes burst independently; B still admitted.
  build(6);proc=start({"TERN_HTTP_WORKERS":"4","TERN_HTTP_USER_RATE_PER_SEC":"1","TERN_HTTP_USER_RATE_BURST":"2"})
  expect("GET","/identity/0",a,200,{"user":A,"path":0})
  expect("GET","/identity/1",a,200,{"user":A,"path":1})
  expect("GET","/identity/2",a,429)
  expect("GET","/identity/2",b,200,{"user":B,"path":2})
  expect("GET","/health",c,200,"OK")
  time.sleep(1.1)
  expect("GET","/identity/3",a,200,{"user":A,"path":3})
  finish(proc,6)
  # Global cap remains independent; an authorized principal cannot bypass it.
  build(3);proc=start({"TERN_HTTP_RATE_PER_SEC":"1","TERN_HTTP_RATE_BURST":"1","TERN_HTTP_USER_RATE_PER_SEC":"100"})
  expect("GET","/health",a,200,"OK");expect("GET","/health",b,429);time.sleep(1.1);expect("GET","/health",b,200,"OK");finish(proc,3)
  # 64 unique principals allowed, last entry authenticates and only health granted.
  tokens=[secrets.token_hex(32) for _ in range(64)]
  file.write_text("\n".join(f"{i+1} {t} -" for i,t in enumerate(tokens))+"\n")
  build(2);proc=start();expect("GET","/health",tokens[-1],200,"OK");expect("GET","/identity/1",tokens[-1],403);finish(proc,2)
 finally:
  if 'proc' in locals() and proc.poll() is None:proc.kill();proc.wait()
print(f"PASS {checks} scoped TLS user authorization, file/grant/framing, quota, concurrency, no cross-tenant data and contract checks")
