#!/usr/bin/env python3
"""Private bearer file, root auth grants, actual typed HTTP, no secret leakage."""
import pathlib,tempfile,subprocess,os,socket,json,http.client,secrets,time,stat,shutil
ROOT=pathlib.Path(__file__).resolve().parents[1];CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
checks=0
def check(ok,detail=None):
 global checks
 assert ok,detail
 checks+=1
def free():
 with socket.socket() as s:s.bind(("127.0.0.1",0));return s.getsockname()[1]
def request(port,method,path,token=None,body=None,ctype="application/json",header=None):
 c=http.client.HTTPConnection("127.0.0.1",port,timeout=4)
 headers={"Content-Type":ctype} if body is not None else {}
 if token is not None:headers["Authorization"]="Bearer "+token
 if header is not None:headers["Authorization"]=header
 c.request(method,path,body=body,headers=headers)
 r=c.getresponse();out=(r.status,r.read(),r.getheader("WWW-Authenticate"),r.getheader("Allow"));c.close();return out
with tempfile.TemporaryDirectory() as d:
 p=pathlib.Path(d);private=p/"private";private.mkdir(mode=0o700);store=p/"store";store.mkdir(mode=0o700)
 key=private/"key";token=secrets.token_hex(32);key.write_text(token+"\n");key.chmod(0o600)
 wrong=secrets.token_hex(32)
 port=free();f=p/"main.tern";exe=p/"server"
 # These requests verify that rejected bodies cannot invoke mutating callbacks.
 cases=[
 ("GET","/health",None,None,401,None,"Bearer",None),
 ("GET","/count/0",wrong,None,401,None,"Bearer",None),
 ("POST","/notes/1",None,b'{"text":"reject"}',401,None,"Bearer",None),
 ("POST","/notes/1",wrong,b'{"text":"reject"}',401,None,"Bearer",None),
 ("GET","/count/0",token,None,200,0,None,None),
 ("GET","/health",token,None,200,"OK",None,None),
 ("POST","/notes/1",token,json.dumps({"text":"Halo 🌊 <x> O'Reilly"}).encode(),200,"Halo 🌊 <x> O'Reilly",None,None),
 ("GET","/notes/1",token,None,200,"Halo 🌊 <x> O'Reilly",None,None),
 ("GET","/count/0",token,None,200,1,None,None),
 ("PUT","/notes/1",token,None,405,None,None,"GET, POST"),
 ("GET","/missing/1",token,None,404,None,None,None),
 ("GET","/notes/01",token,None,400,None,None,None),
 ("POST","/notes/2",token,b'{"text":"x","text":"y"}',400,None,None,None),
 ("POST","/notes/2",token,b'{"text":"'+b'a'*16384+b'"}',413,None,None,None),
 ("GET","/count/0",token,None,200,1,None,None),
 ]
 extra=7
 source=(ROOT/"examples/authenticated_notes/main.tern").read_text().replace("8100",str(port)).replace(",100,",f",{len(cases)+extra},")
 f.write_text(source)
 manifest=f'[permissions]\ndatabase_store="notes"\nnetwork_listen=["127.0.0.1:{port}"]\nnetwork_bearer=true\n'
 (p/"ternscript.toml").write_text(manifest)
 contracts=json.loads(subprocess.check_output([CLI,"contracts",f]))
 check(len(contracts["endpoints"])==3 and all(e.get("authentication")=="bearer" for e in contracts["endpoints"]))
 ctx=json.loads(subprocess.check_output([CLI,"context",f]))
 check("network.auth" in ctx["effects"]["required"])
 check(token not in json.dumps(ctx) and token not in json.dumps(contracts))
 subprocess.run([CLI,"build",f,"-o",exe],check=True)
 check(token.encode() not in exe.read_bytes())
 # Root manifest and browser grant deny.
 (p/"ternscript.toml").write_text(manifest.replace("network_bearer=true","network_bearer=false"))
 r=subprocess.run([CLI,"check",f],capture_output=True,text=True)
 check(r.returncode!=0 and "network_bearer" in r.stderr,r.returncode)
 (p/"ternscript.toml").write_text(manifest)
 ui=p/"ui";ui.mkdir();(ui/"main.tern").write_text('use std.api\nfn done(s:Int,t:Text){}\nprint(api.get_text("read",1,done))')
 (ui/"contracts.json").write_text(json.dumps(contracts))
 (ui/"ternscript.toml").write_text('[permissions.api_contracts.read]\ncontract="contracts.json"\nendpoint=1\n')
 r=subprocess.run([CLI,"check",ui/"main.tern","--target","wasm"],capture_output=True,text=True)
 check(r.returncode!=0 and "operator bearer endpoint" in r.stderr,r.returncode)
 env={k:v for k,v in os.environ.items() if k not in ("TERN_ALLOW_LISTEN","TERN_HTTP_BEARER_FILE","TERN_HTTP_ACCESS_LOG","TERN_ALLOW_DB","TERN_ALLOW_DB_STORE","TERN_DB_STORE_DIR")}
 env.update(TERN_ALLOW_LISTEN=f"127.0.0.1:{port}",TERN_ALLOW_DB_STORE="notes",TERN_DB_STORE_DIR=str(store))
 # Failure before binding: preserve same DB initialization/migration side-effects, no listener.
 def bad_path(path,change=None):
  e=env.copy()
  if path is not None:e["TERN_HTTP_BEARER_FILE"]=str(path)
  if change:e.update(change)
  r=subprocess.run([exe],env=e,capture_output=True,text=True,timeout=3)
  check(r.returncode==0 and r.stdout=="77\n" and "listening" not in r.stderr,(r.returncode,r.stdout))
  check(token not in r.stdout+r.stderr)
 bad_path(None);bad_path(str(key),{"TERN_ALLOW_LISTEN":"127.0.0.1:1"})
 bad_path(private/"missing");bad_path("relative")
 key.chmod(0o644);bad_path(key);key.chmod(0o600)
 private.chmod(0o755);bad_path(key);private.chmod(0o700)
 link=private/"symlink";link.symlink_to(key);bad_path(link);link.unlink()
 dirlink=p/"linked";dirlink.symlink_to(private,target_is_directory=True);bad_path(dirlink/"key");dirlink.unlink()
 hard=private/"hard";os.link(key,hard);bad_path(key);bad_path(hard);hard.unlink()
 fifo=private/"fifo";os.mkfifo(fifo,0o600);bad_path(fifo);fifo.unlink()
 for value in [b"",b"x"*64,b"F"*64,b"f"*63,b"f"*66,b"f"*64+b"\n\n",b"f"*63+b"\0"]:
  key.write_bytes(value);bad_path(key)
 key.write_text(token+"\n")
 env["TERN_HTTP_BEARER_FILE"]=str(key);env["TERN_HTTP_ACCESS_LOG"]="1"
 proc=subprocess.Popen([exe],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
 try:
  line=proc.stderr.readline();check("listening" in line and token not in line)
  for method,path,t,body,status,want,challenge,allow in cases:
   code,data,auth,allowgot=request(port,method,path,t,body)
   check((code,auth,allowgot)==(status,challenge,allow),(method,path,code,auth,allowgot))
   if status==200:check((data.decode() if path=="/health" else json.loads(data))==want)
   elif status==401:check(data==b"")
   check(token.encode() not in data and wrong.encode() not in data)
  # 3 malformed authorization values + one scheme case-insensitive valid.
  for header,status in [("Basic "+token,401),("Bearer  "+token,401),("Bearer "+token+"x",401),("bEaReR "+token,200)]:
   code,data,challenge,_=request(port,"GET","/count/0",header=header)
   check(code==status and (challenge=="Bearer" if status==401 else challenge is None))
  # Duplicate auth headers fail framing; unauthenticated oversized advertised body
  # gets 401 without sending body. Authenticated missing body length gets 411.
  for raw,status in [
   (f"GET /health HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {token}\r\nAuthorization: Bearer {token}\r\n\r\n",400),
   ("POST /notes/99 HTTP/1.1\r\nHost: localhost\r\nContent-Length: 999999\r\nContent-Type: application/json\r\n\r\n",401),
   (f"POST /notes/99 HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\n\r\n",411)
  ]:
   with socket.create_connection(("127.0.0.1",port),timeout=3) as s:
    begin=time.monotonic();s.sendall(raw.encode());resp=s.recv(4096)
    check(resp.startswith(f"HTTP/1.1 {status}".encode()) and time.monotonic()-begin<1.5,status)
  out,err=proc.communicate(timeout=5)
  check(proc.returncode==0 and out=="0\n" and token not in out+err and wrong not in out+err)
  logs=[json.loads(line) for line in err.splitlines() if line.startswith("{")]
  check(len(logs)==len(cases)+extra, len(logs))
  check(all(set(x)=={"event","sequence","status","response_bytes","duration_ms","protected","written"} and x["protected"] for x in logs))
 finally:
  if proc.poll() is None:proc.kill();proc.wait()
 # Actual persisted DB contains only the authorized write.
 f.write_text('use std.db\nassert(db.open_store("notes")==0)\nprint(db.query("SELECT count(*) FROM notes"))')
 r=subprocess.run([CLI,"run",f],env=env,capture_output=True,text=True,timeout=10)
 check(r.returncode==0 and r.stdout=="1\n",r.returncode)
 # Direct client rejects protected operator endpoints.
 script=p/"test.mjs"
 script.write_text(f"""import {{createContractClient}} from {json.dumps((ROOT/"targets/web/contract-client.mjs").as_uri())};
import {{strict as assert}} from "node:assert";
let called=false;const c=createContractClient({json.dumps(contracts)},"http://127.0.0.1:{port}",()=>{{called=true;throw Error("unexpected")}});await assert.rejects(c.call(1,1),/server-side gateway/);assert.equal(called,false);
""")
 subprocess.run(["node",script],check=True,timeout=5);check(True)
print(f"{checks} bearer grant, secret-file, actual HTTP authorization, denial-before-body, persistence and log secrecy checks passed")
