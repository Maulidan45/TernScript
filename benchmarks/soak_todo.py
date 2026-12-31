#!/usr/bin/env python3
"""Isolated durable Todo soak harness; rehearsal is NOT release certification.

One fixed native executable, private synthetic SQLite store, mixed CRUD/read
workload, periodic graceful process restarts with exact state checks. Bounded
sample log, loopback only. No user data, public network or production service.
"""
import argparse,concurrent.futures,datetime,hashlib,json,os,pathlib,socket,subprocess,tempfile,time,http.client,sys
ROOT=pathlib.Path(__file__).resolve().parents[1]
P=argparse.ArgumentParser(description=__doc__)
P.add_argument("--seconds",type=int,default=30)
P.add_argument("--restart-every",type=int,default=10)
P.add_argument("--cycle-interval",type=float,default=1.0)
P.add_argument("--candidate",default="rehearsal")
P.add_argument("--cli",type=pathlib.Path,default=ROOT/"target/release/ternscript")
P.add_argument("--report",required=True,type=pathlib.Path)
A=P.parse_args()
if not 10<=A.seconds<=72*3600 or not 5<=A.restart_every<=A.seconds or not .2<=A.cycle_interval<=5:
 P.error("seconds 10..259200, restart every 5..seconds, cycle interval .2..5s")
if A.seconds==72*3600 and A.candidate=="rehearsal":P.error("72-hour run needs an identified fixed candidate")
if A.report.exists():P.error("choose a new report path")
def sha(p):
 h=hashlib.sha256()
 with p.open("rb") as f:
  for block in iter(lambda:f.read(1<<20),b""):h.update(block)
 return h.hexdigest()
def utc():return datetime.datetime.now(datetime.timezone.utc).isoformat()
def save(report):
 # Report is new path only; periodic updates replace our own temporary file.
 tmp=A.report.with_suffix(A.report.suffix+".tmp")
 tmp.write_text(json.dumps(report,indent=2)+"\n");tmp.replace(A.report)
def proc_rss(pid):
 try:
  for line in pathlib.Path(f"/proc/{pid}/status").read_text().splitlines():
   if line.startswith("VmRSS:"):return int(line.split()[1])*1024
 except FileNotFoundError:pass
 return 0
cli=A.cli.resolve(strict=True);source=ROOT/"examples/todo/server.tern"
report={"scope":"local synthetic Todo lifecycle/durability measurement; not production certification","mode":"fixed-candidate-local-soak" if A.seconds==72*3600 else "rehearsal","candidate":A.candidate,"cli":subprocess.check_output([cli,"--version"],text=True).strip(),"cli_sha256":sha(cli),"todo_source_sha256":sha(source),"duration_requested_seconds":A.seconds,"restart_every_seconds":A.restart_every,"cycle_interval_seconds":A.cycle_interval,"started_utc":utc(),"requests":0,"errors":0,"cycles":0,"successful_restarts":0,"peak_server_rss_bytes":0,"peak_store_bytes":0,"samples":[],"status":"running"}
save(report)
with tempfile.TemporaryDirectory(prefix="tern-soak.",dir=ROOT.parent) as d:
 root=pathlib.Path(d);store=root/"store";store.mkdir(mode=0o700)
 with socket.socket() as s:s.bind(("127.0.0.1",0));port=s.getsockname()[1]
 project=root/"main.tern";project.write_text(source.read_text().replace("8110,1000",f"{port},10000"))
 (root/"ternscript.toml").write_text(f'[permissions]\ndatabase_store="todos"\nnetwork_listen=["127.0.0.1:{port}"]\n')
 exe=root/"server";subprocess.run([cli,"build",project,"--profile","size","-o",exe],check=True,stdout=subprocess.DEVNULL,timeout=60)
 report["test_executable_sha256"]=sha(exe)
 env={k:v for k,v in os.environ.items() if not k.startswith("TERN_")}
 env.update(TERN_ALLOW_LISTEN=f"127.0.0.1:{port}",TERN_ALLOW_DB_STORE="todos",TERN_DB_STORE_DIR=str(store),TERN_HTTP_WORKERS="4",TERN_HTTP_HANDLER_FUEL="20000",TERN_HTTP_GRACEFUL="1")
 states=[0]*8;titles=[""]*8;proc=None;log=None;lat=[]
 def start():
  global proc,log,epoch,epoch_requests
  log=root/"server.log"
  out=log.open("w")
  proc=subprocess.Popen([exe],env=env,stdin=subprocess.DEVNULL,stdout=out,stderr=subprocess.STDOUT)
  out.close()
  deadline=time.monotonic()+15
  while time.monotonic()<deadline and proc.poll() is None:
   if "listening" in log.read_text():epoch=time.monotonic();epoch_requests=report["requests"];return
   time.sleep(.03)
  raise RuntimeError("server startup failed: "+log.read_text()[-800:])
 def stop():
  global proc
  if proc is None:return
  if proc.poll() is not None:raise RuntimeError("unexpected server exit")
  proc.terminate()
  try:proc.wait(timeout=10)
  except subprocess.TimeoutExpired:
   proc.kill();proc.wait();raise RuntimeError("graceful shutdown timed out")
  if proc.returncode!=0:raise RuntimeError("nonzero graceful shutdown: "+str(proc.returncode))
  proc=None
 def request(path,want,body=None):
  t=time.perf_counter();c=http.client.HTTPConnection("127.0.0.1",port,timeout=5)
  try:
   payload=None if body is None else json.dumps(body,ensure_ascii=False).encode()
   c.request("GET" if body is None else "POST",path,payload,{} if body is None else {"Content-Type":"application/json"})
   r=c.getresponse();raw=r.read()
   if r.status!=200 or json.loads(raw)!=want:raise ValueError(f"unexpected result {path}: HTTP{r.status}")
   return round((time.perf_counter()-t)*1000,4)
  finally:c.close()
 def ask(path,want,body=None):
  lat.append(request(path,want,body));report["requests"]+=1
 def summary():
  ask("/summary/0",{"total":sum(x>0 for x in states),"pending":states.count(1),"completed":states.count(2),"states":states})
 def verify():
  summary()
  for i in range(8):
   ask(f"/todo/{i+1}",titles[i]);ask(f"/state/{i+1}",states[i])
 def sample(start):
  ordered=sorted(lat)
  def q(p):return ordered[int((len(ordered)-1)*p)] if ordered else None
  report["samples"].append({"elapsed_seconds":round(time.monotonic()-start,3),"interval_requests":len(ordered),"p50_ms":q(.5),"p95_ms":q(.95),"p99_ms":q(.99),"requests":report["requests"],"peak_server_rss_bytes":report["peak_server_rss_bytes"],"peak_store_bytes":report["peak_store_bytes"]})
  lat.clear();save(report)
 began=time.monotonic();last=began
 try:
  start();verify()
  while time.monotonic()-began<A.seconds:
   cyc=report["cycles"];i=cyc%8;slot=i+1
   title=f"synthetic-{cyc} 🌊 <literal> O'Reilly"
   ask(f"/todo/{slot}",title,{"text":title})
   titles[i]=title
   if states[i]==0:states[i]=1
   action=2 if states[i]==2 else 1
   states[i]=1 if action==2 else 2
   ask(f"/state/{slot}",states[i],{"action":action})
   if cyc%5==4:
    ask(f"/state/{slot}",0,{"action":3});states[i]=0;titles[i]=""
   # Parallel read-only workload against expected stable state. Actual
   # native HTTP workers are concurrent, application callbacks serial.
   requests=[(f"/todo/{j+1}",titles[j]) for j in (i,(i+1)%8)]+[(f"/state/{j+1}",states[j]) for j in (i,(i+1)%8)]
   with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
    values=list(pool.map(lambda x:request(*x),requests))
   lat.extend(values);report["requests"]+=len(values)
   summary();report["cycles"]+=1
   if proc.poll() is not None:raise RuntimeError("server terminated unexpectedly")
   report["peak_server_rss_bytes"]=max(report["peak_server_rss_bytes"],proc_rss(proc.pid))
   report["peak_store_bytes"]=max(report["peak_store_bytes"],sum(x.stat().st_size for x in store.iterdir() if x.is_file()))
   if time.monotonic()-epoch>=A.restart_every or report["requests"]-epoch_requests>=9000:
    stop();start();verify();report["successful_restarts"]+=1
   if time.monotonic()-last>=min(60,A.restart_every):
    sample(began);last=time.monotonic()
   time.sleep(min(A.cycle_interval,max(0,began+A.seconds-time.monotonic())))
  # Final durable-state check across a distinct restart.
  stop();start();verify();report["successful_restarts"]+=1;stop()
  report["status"]="pass";report["elapsed_seconds"]=round(time.monotonic()-began,3);report["finished_utc"]=utc();sample(began)
 except BaseException as e:
  report["status"]="fail";report["errors"]+=1;report["failure"]=str(e)[:1000];report["elapsed_seconds"]=round(time.monotonic()-began,3);report["finished_utc"]=utc();sample(began)
  raise
 finally:
  if proc is not None and proc.poll() is None:proc.kill();proc.wait()
print(json.dumps({k:report[k] for k in ("status","duration_requested_seconds","elapsed_seconds","requests","errors","cycles","successful_restarts","peak_server_rss_bytes","peak_store_bytes")},indent=2))
