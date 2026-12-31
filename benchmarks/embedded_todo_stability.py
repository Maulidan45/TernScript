#!/usr/bin/env python3
"""Isolated embedded Todo sustained load rehearsal; NOT a 72-hour release soak.

One fixed native executable, private synthetic SQLite store, mixed CRUD/read
workload, periodic graceful process restarts with exact state checks. Bounded
sample log, loopback only. No user data, public network or production service.
"""
import argparse,concurrent.futures,datetime,hashlib,json,os,pathlib,socket,subprocess,tempfile,time,http.client,sys,shutil,sqlite3
ROOT=pathlib.Path(__file__).resolve().parents[1]
P=argparse.ArgumentParser(description=__doc__)
P.add_argument("--source-root",required=True,type=pathlib.Path)
P.add_argument("--seconds",type=int,default=90)
P.add_argument("--clients",type=int,default=16)
P.add_argument("--burst",type=int,default=32)
P.add_argument("--runtime-archive",type=pathlib.Path)
P.add_argument("--wake-poll",action="store_true")
P.add_argument("--restart-every",type=int,default=10)
P.add_argument("--cycle-interval",type=float,default=1.0)
P.add_argument("--candidate",default="rehearsal")
P.add_argument("--cli",type=pathlib.Path,required=True)
P.add_argument("--report",required=True,type=pathlib.Path)
A=P.parse_args()
if not 10<=A.seconds<=600 or not 5<=A.restart_every<=A.seconds or not .02<=A.cycle_interval<=5 or not 1<=A.clients<=64 or not 4<=A.burst<=128:
 P.error("seconds 10..600, restart every 5..seconds, cycle interval .02..5s, clients1..64, burst4..128")
ROOT=A.source_root.resolve(strict=True)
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
report={"scope":"local synthetic Todo lifecycle/durability measurement; not production certification","mode":"sustained-load-rehearsal","clients":A.clients,"burst":A.burst,"server_cpu_seconds":0,"runtime_archive_sha256":sha(A.runtime_archive) if A.runtime_archive else None,"wake_poll":A.wake_poll,"candidate":A.candidate,"cli":subprocess.check_output([cli,"--version"],text=True).strip(),"cli_sha256":sha(cli),"todo_source_sha256":sha(source),"duration_requested_seconds":A.seconds,"restart_every_seconds":A.restart_every,"cycle_interval_seconds":A.cycle_interval,"started_utc":utc(),"requests":0,"errors":0,"cycles":0,"successful_restarts":0,"peak_server_rss_bytes":0,"peak_store_bytes":0,"samples":[],"status":"running"}
save(report)
with tempfile.TemporaryDirectory(prefix="tern-soak.",dir=ROOT.parent) as d:
 root=pathlib.Path(d);store=root/"store";store.mkdir(mode=0o700)
 with socket.socket() as s:s.bind(("127.0.0.1",0));port=s.getsockname()[1]
 project=root/"todo";shutil.copytree(ROOT/"examples/todo",project)
 (project/"server.tern").write_text(source.read_text().replace("8110,1000",f"{port},10000"))
 manifest=project/"ternscript.toml";manifest.write_text(manifest.read_text().replace("8110",str(port)))
 (project/"ui/contracts.json").write_bytes(subprocess.check_output([cli,"contracts",project/"server.tern"],timeout=30))
 buildenv={**os.environ}
 if A.runtime_archive:buildenv["TERN_FULL_LIB"]=str(A.runtime_archive.resolve(strict=True))
 exe=root/"server";subprocess.run([cli,"build-app",project,"-o",exe],env=buildenv,check=True,stdout=subprocess.DEVNULL,timeout=90)
 report["test_executable_sha256"]=sha(exe)
 env={k:v for k,v in os.environ.items() if not k.startswith("TERN_")}
 env.update(PATH="/nonexistent",TERN_ALLOW_EMBEDDED_UI="loopback",TERN_ALLOW_LISTEN=f"127.0.0.1:{port}",TERN_ALLOW_DB_STORE="todos",TERN_DB_STORE_DIR=str(store),TERN_HTTP_WORKERS="4",TERN_HTTP_HANDLER_FUEL="20000",TERN_HTTP_GRACEFUL="1")
 if A.wake_poll:env["TERN_HTTP_WAKE_POLL"]="1"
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
  try:
   fields=pathlib.Path(f"/proc/{proc.pid}/stat").read_text().rsplit(")",1)[1].split()
   report["server_cpu_seconds"]+= (int(fields[11])+int(fields[12]))/os.sysconf("SC_CLK_TCK")
  except FileNotFoundError:raise RuntimeError("server disappeared before resource sampling")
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
   c.request("GET" if body is None else "POST",path,payload,{} if body is None else {"Content-Type":"application/json","Origin":f"http://127.0.0.1:{port}"})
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
   requests=[(f"/todo/{j%8+1}",titles[j%8]) if j%2==0 else (f"/state/{j%8+1}",states[j%8]) for j in range(A.burst)]
   with concurrent.futures.ThreadPoolExecutor(max_workers=A.clients) as pool:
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
  data=(store/"todos.terndb").read_bytes()
  assert data[:8]==b"TERNDB1\0" and hashlib.sha256(data[40:]).digest()==data[8:40]
  raw=root/"inspect.sqlite";raw.write_bytes(data[40:])
  with sqlite3.connect(f"file:{raw}?mode=ro",uri=True) as db:
   assert db.execute("pragma integrity_check").fetchone()==("ok",)
   actual=db.execute("select id,title,done from todos order by id").fetchall()
   assert actual==[(i+1,titles[i],states[i]-1) for i in range(8) if states[i]],actual
  report["exact_final_snapshot"]=True
  report["status"]="pass";report["elapsed_seconds"]=round(time.monotonic()-began,3);report["finished_utc"]=utc();sample(began)
 except BaseException as e:
  report["status"]="fail";report["errors"]+=1;report["failure"]=str(e)[:1000];report["elapsed_seconds"]=round(time.monotonic()-began,3);report["finished_utc"]=utc();sample(began)
  raise
 finally:
  if proc is not None and proc.poll() is None:proc.kill();proc.wait()
print(json.dumps({k:report[k] for k in ("status","duration_requested_seconds","elapsed_seconds","requests","errors","cycles","successful_restarts","peak_server_rss_bytes","peak_store_bytes")},indent=2))
