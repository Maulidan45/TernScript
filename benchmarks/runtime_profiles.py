#!/usr/bin/env python3
"""Compare same compiler/source, optimized native archive variants.
Synthetic actual loopback HTTP/TLS+SQLite only; not production certification.
No user secrets, public endpoints, data, or dependencies.
"""
import argparse,concurrent.futures,hashlib,http.client,json,os,pathlib,secrets,socket,ssl,statistics,subprocess,tempfile,time,threading
ROOT=pathlib.Path(__file__).resolve().parents[1]
P=argparse.ArgumentParser(description=__doc__)
P.add_argument("--baseline",type=pathlib.Path,default=ROOT/"dist")
P.add_argument("--compact",type=pathlib.Path,default=ROOT/"target/compact")
P.add_argument("--cli",type=pathlib.Path,default=ROOT/"dist/ternscript-linux-x86_64")
P.add_argument("--report",type=pathlib.Path,required=True)
P.add_argument("--rounds",type=int,default=3,choices=range(3,6))
a=P.parse_args()
assert not a.report.exists()
cli=a.cli.resolve(strict=True)
dirs={"release":a.baseline.resolve(strict=True),"compact":a.compact.resolve(strict=True)}
def sha(p):
 h=hashlib.sha256()
 with p.open("rb") as f:
  for c in iter(lambda:f.read(1<<20),b""):h.update(c)
 return h.hexdigest()
base={k:v for k,v in os.environ.items() if not k.startswith("TERN_")}
if "TERN_WASM_LD" in os.environ:base["TERN_WASM_LD"]=os.environ["TERN_WASM_LD"]
libs={"HTTP":"http","DB":"db","FULL":"full","TASK":"task","TEXT":"text","REDIS":"redis","MARIADB":"mariadb","MONGODB":"mongodb","FIRESTORE":"firestore","FIRESTORE_WEB":"firestore_web"}
def env(v):
 return base|{"TERN_TEST_CLI":str(cli),**{f"TERN_{k}_LIB":str(dirs[v]/f"libtern_{s}.a") for k,s in libs.items()}}
def run(args,v=None,timeout=120):
 r=subprocess.run(list(map(str,args)),env=env(v) if v else base,capture_output=True,text=True,timeout=timeout)
 assert r.returncode==0,(r.args,r.returncode,r.stdout[-1000:],r.stderr[-1000:])
 return r.stdout
def port():
 with socket.socket() as s:s.bind(("127.0.0.1",0));return s.getsockname()[1]
def quant(xs,p):
 s=sorted(xs);return round(s[int((len(s)-1)*p)],4)
def rss(pid):
 try:
  data=pathlib.Path(f"/proc/{pid}/status").read_text().splitlines()
  return int(next(x for x in data if x.startswith("VmHWM:")).split()[1])*1024
 except (FileNotFoundError,StopIteration):return 0
def tls_round(root,v,seq):
 loc=root/f"tls-{v}-{seq}";loc.mkdir()
 private=loc/"private";private.mkdir(mode=0o700)
 store=loc/"store";store.mkdir(mode=0o700)
 cert=private/"cert.pem";key=private/"key.pem"
 run(["openssl","req","-x509","-newkey","ec","-pkeyopt","ec_paramgen_curve:prime256v1","-nodes","-days","1","-subj","/CN=localhost","-addext","subjectAltName=DNS:localhost,IP:127.0.0.1","-keyout",key,"-out",cert])
 cert.chmod(0o600);key.chmod(0o600)
 x,y=[secrets.token_hex(32) for _ in range(2)];tokens=private/"users"
 tokens.write_text(f"7 {x} GET:/identity,POST:/write,GET:/count,GET:/profile,POST:/memo\n9 {y} GET:/identity,GET:/count,GET:/profile\n");tokens.chmod(0o600)
 p=port();src=loc/"main.tern"
 template=ROOT/"examples/scoped_users"
 src.write_text((template/"main.tern").read_text().replace("8140",str(p)).replace(",100,",",10000,"))
 (loc/"ternscript.toml").write_text((template/"ternscript.toml").read_text().replace("8140",str(p)))
 exe=loc/"server"
 run([cli,"build",src,"--profile","size","-o",exe],v)
 context=ssl.create_default_context(cafile=str(cert))
 server_env=base|{"TERN_ALLOW_LISTEN":f"127.0.0.1:{p}","TERN_ALLOW_USERS":"loopback","TERN_HTTP_USERS_FILE":str(tokens),"TERN_HTTP_TLS_CERT_FILE":str(cert),"TERN_HTTP_TLS_KEY_FILE":str(key),"TERN_ALLOW_DB_STORE":"users","TERN_DB_STORE_DIR":str(store),"TERN_HTTP_WORKERS":"4","TERN_HTTP_GRACEFUL":"1","TERN_HTTP_USER_RATE_PER_SEC":"10000","TERN_HTTP_USER_RATE_BURST":"10000"}
 proc=None;peak=0
 def start(epoch):
  nonlocal proc
  log=loc/f"server-{epoch}.log"
  with log.open("w") as f:proc=subprocess.Popen([exe],env=server_env,stdout=f,stderr=f)
  deadline=time.monotonic()+10
  while time.monotonic()<deadline and proc.poll() is None:
   if "listening" in log.read_text():return
   time.sleep(.02)
  raise RuntimeError("TLS test listener failed")
 def stop():
  nonlocal proc,peak
  assert proc and proc.poll() is None
  peak=max(peak,rss(proc.pid));proc.terminate();proc.wait(timeout=10)
  assert proc.returncode==0,proc.returncode
  proc=None
 def request(method,path,token,want,status=200,body=None):
  st=time.perf_counter()
  c=http.client.HTTPSConnection("localhost",p,context=context,timeout=10)
  try:
   headers={"Authorization":"Bearer "+token}
   payload=None
   if body is not None:
    payload=json.dumps(body).encode();headers["Content-Type"]="application/json"
   c.request(method,path,body=payload,headers=headers)
   r=c.getresponse();data=r.read()
   assert r.status==status and (status!=200 or json.loads(data)==want),(path,r.status,status)
   assert x.encode() not in data and y.encode() not in data
   return (time.perf_counter()-st)*1000
  finally:c.close()
 try:
  start(1)
  def worker(i):
   result=[]
   for j in range(8):
    ID=i*8+j
    if i%2==0:result.append(request("POST",f"/write/{ID}",x,{"user":7,"path":ID},body={"claimed":9}))
    else:result.append(request("GET",f"/identity/{ID}",y,{"user":9,"path":ID}))
   return result
  began=time.perf_counter()
  with concurrent.futures.ThreadPoolExecutor(max_workers=16) as e:
   latency=[v for values in e.map(worker,range(16)) for v in values]
  elapsed=time.perf_counter()-began
  assert len(latency)==128
  request("GET","/count/0",x,64);request("GET","/count/0",y,0)
  request("POST","/write/100",y,None,status=403,body={"claimed":7})
  stop();start(2);request("GET","/count/0",x,64);request("GET","/count/0",y,0);stop()
  for log in loc.glob("server-*.log"):assert x not in log.read_text() and y not in log.read_text()
  return {"variant":v,"round":seq,"clients":16,"requests":128,"writes":64,"errors":0,"elapsed_s":round(elapsed,4),"requests_per_sec":round(128/elapsed,3),"p50_ms":quant(latency,.5),"p95_ms":quant(latency,.95),"p99_ms":quant(latency,.99),"peak_server_rss_bytes":peak,"storage_bytes":sum(f.stat().st_size for f in store.rglob("*") if f.is_file()),"executable_bytes":exe.stat().st_size,"durability_verified":True,"denial_verified":True}
 finally:
  if proc and proc.poll() is None:proc.kill();proc.wait()

r={"scope":"Identical compiler/source and actual loopback workloads, repeated alternating runs; no production-scale claim","compiler":{"version":run([cli,"--version"]).strip(),"sha256":sha(cli),"bytes":cli.stat().st_size},"archives":{},"applications":{},"http":[],"scoped_tls_sqlite":[],"scale":{}}
for name in libs.values():
 n=f"libtern_{name}.a"
 r["archives"][n]={v:{"bytes":(d/n).stat().st_size,"sha256":sha(d/n)} for v,d in dirs.items()}
apps={
 "hello":"examples/hello.tern","context-task":"examples/context_tasks/main.tern","text":"examples/text/main.tern","sqlite":"examples/terndb/main.tern","typed-http":"examples/benchmark_server/main.tern","todo":"examples/todo/server.tern","hybrid":"examples/hybrid_fullstack/server.tern","hydration":"examples/hydrated/server.tern","scoped-users":"examples/scoped_users/main.tern","firestore-api":"examples/firestore_api/main.tern","postgres":"examples/postgres/main.tern","redis":"examples/redis/main.tern","mariadb":"examples/mariadb/main.tern","mongodb":"examples/mongodb/main.tern","firestore":"examples/firestore/main.tern"}
def save():
 tmp=a.report.with_suffix(".tmp");tmp.write_text(json.dumps(r,indent=2)+"\n");tmp.replace(a.report)
with tempfile.TemporaryDirectory(prefix="tern-runtime-ab.",dir=ROOT.parent) as d:
 root=pathlib.Path(d)
 for name,source in apps.items():
  r["applications"][name]={"source_sha256":sha(ROOT/source)}
  for v in dirs:
   out=root/(name+"-"+v)
   t=time.perf_counter();run([cli,"build",ROOT/source,"--profile","size","-o",out],v)
   r["applications"][name][v]={"bytes":out.stat().st_size,"build_seconds":round(time.perf_counter()-t,4)}
  print(name,r["applications"][name]["release"]["bytes"],r["applications"][name]["compact"]["bytes"],flush=True)
 save()
 for seq in range(a.rounds):
  order=("release","compact") if seq%2==0 else ("compact","release")
  for v in order:
   for n in (16,32):
    data=json.loads(run(["python3",ROOT/"benchmarks/http_parallel.py","--clients",n,"--per-client",64,"--workers",4],v,timeout=120))
    sample=data["results"][0];sample.update(variant=v,round=seq)
    assert sample["errors"]==0 and sample["drained_exact_cap"]
    r["http"].append(sample);print("HTTP",seq,v,n,sample["successful_requests_per_sec"],sample["p95_ms"],flush=True);save()
   sample=tls_round(root,v,seq)
   r["scoped_tls_sqlite"].append(sample);print("TLS+SQLite",seq,v,sample["requests_per_sec"],sample["p95_ms"],sample["peak_server_rss_bytes"],flush=True);save()
 for v in dirs:
  r["scale"][v]=json.loads(run(["python3",ROOT/"tests/measure_scale.py"],v,timeout=120));save()
 r["summary"]={}
 for label,rows,metric in [("http16",[x for x in r["http"] if x["clients"]==16],"successful_requests_per_sec"),("http32",[x for x in r["http"] if x["clients"]==32],"successful_requests_per_sec"),("tls_sqlite",r["scoped_tls_sqlite"],"requests_per_sec")]:
  r["summary"][label]={}
  for v in dirs:
   records=[x for x in rows if x["variant"]==v]
   r["summary"][label][v]={"median_requests_per_sec":statistics.median(x[metric] for x in records),"median_p95_ms":statistics.median(x["p95_ms"] for x in records),"total_requests":sum(x["requests"] for x in records),"errors":sum(x["errors"] for x in records)}
   if "peak_server_rss_bytes" in records[0]:r["summary"][label][v]["median_peak_rss_bytes"]=statistics.median(x["peak_server_rss_bytes"] for x in records)
 r["status"]="pass";save()
print(json.dumps(r["summary"],indent=2))
