#!/usr/bin/env python3
"""Actual TLS tenant workspace with independent scoped users, durable exact data."""
import hashlib,http.client,json,os,pathlib,secrets,socket,sqlite3,ssl,subprocess,tempfile,time
PROJECT=pathlib.Path(os.environ.get("TERN_AUDIT_SOURCE_ROOT",pathlib.Path(__file__).resolve().parents[1])).resolve()
FIXTURE=pathlib.Path(os.environ.get("TERN_TENANT_FIXTURE_ROOT",pathlib.Path(__file__).resolve().parents[1]/"examples/tenant_workspace")).resolve()
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",PROJECT/"target/release/ternscript")).resolve()
checks=0
def check(ok,detail=None):
 global checks
 assert ok,detail
 checks+=1
def run(*args,env=None):
 r=subprocess.run(list(map(str,args)),env=env,capture_output=True,text=True,timeout=60)
 check(r.returncode==0,(args,r.stdout,r.stderr));return r.stdout
with tempfile.TemporaryDirectory(prefix="tern-tenant-workspace-") as d:
 root=pathlib.Path(d).resolve();tls=root/"tls";auth=root/"auth";store=root/"store";back=root/"back";restored=root/"restored"
 for p in (tls,auth,store,back,restored):p.mkdir(mode=0o700)
 cert=tls/"cert.pem";key=tls/"key.pem"
 run("openssl","req","-x509","-newkey","ec","-pkeyopt","ec_paramgen_curve:prime256v1","-nodes","-days","1","-subj","/CN=localhost","-addext","subjectAltName=DNS:localhost,IP:127.0.0.1","-keyout",key,"-out",cert)
 key.chmod(0o600);cert.chmod(0o600)
 a,b,c,wrong=(secrets.token_hex(32) for _ in range(4))
 A,B,C=7,13,23
 full="GET:/draft,POST:/draft,GET:/usage,POST:/usage";read="GET:/draft,GET:/usage"
 users=auth/"users";users.write_text(f"{A} {a} {full}\n{B} {b} {read}\n{C} {c} {full}\n");users.chmod(0o600)
 with socket.socket() as s:s.bind(("127.0.0.1",0));port=s.getsockname()[1]
 src=root/"main.tern";src.write_text((FIXTURE/"main.tern").read_text().replace("8161",str(port)))
 (root/"ternscript.toml").write_text((FIXTURE/"ternscript.toml").read_text().replace("8161",str(port)))
 contracts=run(CLI,"contracts",src)
 check(all(secret not in contracts for secret in (a,b,c,wrong)))
 binary=root/"workspace";run(CLI,"build",src,"--profile","size","-o",binary)
 env={k:v for k,v in os.environ.items() if not k.startswith("TERN_HTTP_") and not k.startswith("TERN_ALLOW_") and k!="TERN_DB_STORE_DIR"}
 env.update(TERN_ALLOW_LISTEN=f"127.0.0.1:{port}",TERN_ALLOW_USERS="loopback",TERN_HTTP_USERS_FILE=str(users),TERN_HTTP_TLS_CERT_FILE=str(cert),TERN_HTTP_TLS_KEY_FILE=str(key),TERN_ALLOW_DB_STORE="workspace",TERN_DB_STORE_DIR=str(store),TERN_HTTP_GRACEFUL="1",TERN_HTTP_WORKERS="4",TERN_HTTP_ACCESS_LOG="1")
 ctx=ssl.create_default_context(cafile=str(cert))
 proc=None;logs=[]
 def start(db=store):
  log=root/f"server-{len(logs)}.log";logs.append(log)
  out=log.open("w");p=subprocess.Popen([binary],env={**env,"TERN_DB_STORE_DIR":str(db)},stdout=out,stderr=out);out.close()
  deadline=time.monotonic()+8
  while time.monotonic()<deadline and p.poll() is None:
   if "listening" in log.read_text():return p
   time.sleep(.03)
  if p.poll() is None:p.kill();p.wait()
  raise RuntimeError(log.read_text())
 def stop(p):
  check(p.poll() is None);p.terminate()
  try:p.wait(timeout=8)
  except subprocess.TimeoutExpired:p.kill();p.wait()
  check(p.returncode==0,p.returncode)
 def ask(token,path,want,body=None,code=200):
  conn=http.client.HTTPSConnection("127.0.0.1",port,context=ctx,timeout=5)
  headers={} if token is None else {"Authorization":"Bearer "+token}
  data=None if body is None else json.dumps(body,ensure_ascii=False).encode()
  if data is not None:headers["Content-Type"]="application/json"
  try:
   conn.request("GET" if data is None else "POST",path,data,headers)
   r=conn.getresponse();raw=r.read();check(r.status==code,(path,r.status,code))
   if code==200:check(json.loads(raw)==want,(path,raw,want))
   else:check(all(t.encode() not in raw for t in (a,b,c,wrong)))
  finally:conn.close()
 memoA="Private A 🌊 ' OR 1=1 --"
 memoC="Private C <literal>"
 def verify():
  ask(a,"/draft/1",memoA);ask(c,"/draft/1",memoC);ask(b,"/draft/1","")
  ask(a,"/usage/1",5);ask(c,"/usage/1",9);ask(b,"/usage/1",0)
 def snapshot(db):
  data=(db/"workspace.terndb").read_bytes();check(data[:8]==b"TERNDB1\0" and hashlib.sha256(data[40:]).digest()==data[8:40])
  raw=root/"inspect.sqlite";raw.write_bytes(data[40:])
  with sqlite3.connect(f"file:{raw}?mode=ro",uri=True) as db:
   check(db.execute("pragma integrity_check").fetchone()==("ok",))
   check(db.execute("select owner,body from drafts order by owner").fetchall()==[(A,memoA),(C,memoC)])
   check(db.execute("select owner,used from usage order by owner").fetchall()==[(A,5),(C,9)])
  return hashlib.sha256(data).hexdigest()
 try:
  proc=start()
  ask(None,"/draft/1",None,code=401);ask(wrong,"/usage/1",None,code=401)
  ask(a,"/draft/1","");ask(c,"/draft/1","")
  ask(a,"/draft/1",memoA,{"text":memoA})
  ask(c,"/draft/1",memoC,{"text":memoC})
  ask(b,"/draft/1",None,{"text":"not allowed"},code=403)
  ask(b,"/usage/1",None,{"delta":7,"claimedOwner":A},code=403)
  ask(a,"/usage/1",5,{"delta":5,"claimedOwner":C})
  ask(c,"/usage/1",9,{"delta":9,"claimedOwner":A})
  ask(a,"/draft/23","");ask(a,"/draft/23","",{"text":"attack"})
  ask(c,"/usage/7",-1,{"delta":10,"claimedOwner":A})
  ask(a,"/usage/1",-1,{"delta":-1,"claimedOwner":C})
  ask(a,"/usage/1",-1,{"delta":101,"claimedOwner":C})
  verify();stop(proc);proc=None;initial=snapshot(store)
  proc=start();verify();stop(proc);proc=None;check(snapshot(store)==initial)
  archive=back/"workspace.terndb";run(CLI,"db","backup","workspace","--from",store,"-o",archive)
  run(CLI,"db","restore","workspace","--from",archive,"--to",restored)
  proc=start(restored);verify();stop(proc);proc=None
  check(snapshot(restored)==snapshot(store)==initial)
  all_logs="".join(f.read_text() for f in logs)
  check(all(secret not in all_logs for secret in (a,b,c,wrong)))
 finally:
  if proc is not None and proc.poll() is None:proc.kill();proc.wait()
print(f"PASS {checks} actual TLS tenant workspace operations, authenticated owner isolation, scope denials, durable restart/backup/restore and no credential leakage.")
