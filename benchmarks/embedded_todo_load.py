#!/usr/bin/env python3
"""Representative local embedded Todo load, durability and bounded admission rehearsal."""
import argparse
import concurrent.futures
import datetime
import hashlib
import http.client
import json
import os
import pathlib
import shutil
import socket
import sqlite3
import subprocess
import tempfile
import threading
import time

P=argparse.ArgumentParser(description=__doc__)
P.add_argument("--source-root",required=True,type=pathlib.Path)
P.add_argument("--cli",required=True,type=pathlib.Path)
P.add_argument("--report",required=True,type=pathlib.Path)
P.add_argument("--baseline-cli",type=pathlib.Path,help="optional previously verified compiler for compatible executable rollback")
P.add_argument("--requests",type=int,default=256)
P.add_argument("--runtime-archive",type=pathlib.Path,help="explicit trusted full runtime archive to compare compact profile")
P.add_argument("--wake-poll",action="store_true",help="opt-in Linux readiness transport")
P.add_argument("--asset-mix",action="store_true",help="mix exact static bytes with typed database requests")
P.add_argument("--server-cpus",default="",help="comma-separated CPU IDs; pair with disjoint client CPUs")
P.add_argument("--client-cpus",default="",help="comma-separated CPU IDs")
P.add_argument("--clients",default="1,4,16,32")
P.add_argument("--workers",default="1,2,4,8")
A=P.parse_args()
clients=[int(x) for x in A.clients.split(",")]
workers=[int(x) for x in A.workers.split(",")]
assert 32<=A.requests<=4096 and all(1<=x<=64 for x in clients) and all(1<=x<=8 for x in workers)
assert len(set(clients))==len(clients) and len(set(workers))==len(workers) and not A.report.exists()
ROOT=A.source_root.resolve(strict=True);CLI=A.cli.resolve(strict=True)
allowed=os.sched_getaffinity(0)
server_cpus={int(x) for x in A.server_cpus.split(",") if x}
client_cpus={int(x) for x in A.client_cpus.split(",") if x}
assert (not server_cpus and not client_cpus) or (bool(server_cpus and client_cpus) and server_cpus|client_cpus<=allowed and not server_cpus&client_cpus)
if client_cpus:os.sched_setaffinity(0,client_cpus)
build_env={**os.environ}
if A.runtime_archive:
 build_env["TERN_FULL_LIB"]=str(A.runtime_archive.resolve(strict=True))
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def utc():return datetime.datetime.now(datetime.timezone.utc).isoformat()
def save(report):
 tmp=A.report.with_suffix(A.report.suffix+".tmp")
 tmp.write_text(json.dumps(report,indent=2)+"\n")
 tmp.replace(A.report)
def check(ok,detail):
 if not ok:raise AssertionError(detail)
def cmd(args,env=None):
 r=subprocess.run(list(map(str,args)),env=env,capture_output=True,text=True,timeout=90)
 check(r.returncode==0,(args,r.stdout,r.stderr));return r.stdout
def metric(pid):
 try:
  stat_fields=pathlib.Path(f"/proc/{pid}/stat").read_text().rsplit(")",1)[1].strip().split()
  rss=next(int(x.split()[1])*1024 for x in pathlib.Path(f"/proc/{pid}/status").read_text().splitlines() if x.startswith("VmRSS:"))
  ticks=int(stat_fields[11])+int(stat_fields[12])
  return rss,ticks
 except (FileNotFoundError,StopIteration):return 0,0
def percent(values,p):
 s=sorted(values)
 return round(s[min(len(s)-1,int((len(s)-1)*p))],4)
report={"scope":"local synthetic embedded Todo; not public production, million-concurrent proof or 72h soak",
        "started_utc":utc(),"status":"running","cli_version":cmd([CLI,"--version"]).strip(),
        "cli_sha256":sha(CLI),"requests_per_matrix_cell":A.requests,"clients":clients,"workers":workers,
        "matrix":[],"errors":0,"successful_restarts":0,"server_cpus":sorted(server_cpus),"client_cpus":sorted(client_cpus),
        "wake_poll":A.wake_poll,"asset_mix":A.asset_mix,"runtime_archive_sha256":sha(A.runtime_archive) if A.runtime_archive else None}
save(report)
try:
 with tempfile.TemporaryDirectory(prefix="tern-embedded-load-") as d:
  root=pathlib.Path(d).resolve();project=root/"todo"
  shutil.copytree(ROOT/"examples/todo",project)
  with socket.socket() as s:s.bind(("127.0.0.1",0));port=s.getsockname()[1]
  backend=project/"server.tern"
  backend.write_text(backend.read_text().replace('8110,1000',f'{port},10000'))
  manifest=project/"ternscript.toml";manifest.write_text(manifest.read_text().replace("8110",str(port)))
  (project/"ui/contracts.json").write_text(cmd([CLI,"contracts",backend]))
  binary=root/"todo-native";cmd([CLI,"build-app",project,"-o",binary],env=build_env)
  rollback=root/"todo-previous"
  prior=A.baseline_cli.resolve(strict=True) if A.baseline_cli else CLI
  previous=root/"previous-project";shutil.copytree(project,previous)
  page=previous/"ui/index.html";page.write_text(page.read_text().replace("<title>TernScript Tasks</title>","<title>TernScript Tasks Previous</title>"))
  cmd([prior,"build-app",previous,"-o",rollback])
  check(sha(rollback)!=sha(binary),"rollback app should be a distinct compatible binary")
  report.update({"rollback_compiler_sha256":sha(prior),"rollback_executable_sha256":sha(rollback),"executable_sha256":sha(binary),"executable_bytes":binary.stat().st_size,
                 "reference_source_sha256":sha(ROOT/"examples/todo/server.tern"),"fixture_source_sha256":sha(backend),
                 "fixture_port":port,"serve_request_cap":10000})
  store=root/"live";store.mkdir(mode=0o700);backups=root/"backups";backups.mkdir(mode=0o700);restored=root/"restored";restored.mkdir(mode=0o700)
  origin=f"http://127.0.0.1:{port}"
  base={k:v for k,v in os.environ.items() if not k.startswith("TERN_")}
  env={**base,"PATH":"/nonexistent","TERN_ALLOW_EMBEDDED_UI":"loopback","TERN_ALLOW_LISTEN":f"127.0.0.1:{port}",
       "TERN_ALLOW_DB_STORE":"todos","TERN_DB_STORE_DIR":str(store),"TERN_HTTP_HANDLER_FUEL":"20000",
       "TERN_HTTP_GRACEFUL":"1"}
  proc=None
  def start(w,db=store,program=binary):
   log=root/"server.log"
   out=log.open("w")
   argv=[program] if not server_cpus else ["/usr/bin/taskset","-c",",".join(map(str,sorted(server_cpus))),program]
   p=subprocess.Popen(argv,env={**env,"TERN_HTTP_WORKERS":str(w),"TERN_DB_STORE_DIR":str(db),**({"TERN_HTTP_WAKE_POLL":"1"} if A.wake_poll else {})},stdout=out,stderr=out,stdin=subprocess.DEVNULL)
   out.close();deadline=time.monotonic()+10
   while time.monotonic()<deadline and p.poll() is None:
    if "listening" in log.read_text():return p
    time.sleep(.02)
   if p.poll() is None:p.kill();p.wait()
   raise RuntimeError(log.read_text()[-1000:])
  def stop(p):
   check(p.poll() is None,"server exited early")
   p.terminate()
   try:p.wait(timeout=10)
   except subprocess.TimeoutExpired:p.kill();p.wait();raise RuntimeError("graceful stop timeout")
   check(p.returncode==0,("server exit",p.returncode))
  assets={"/style.css":(project/"ui/style.css").read_bytes(),"/tern-host.mjs":(ROOT/"targets/wasm/tern-host.mjs").read_bytes(),"/index.html":(project/"ui/index.html").read_bytes()}
  def request_asset(path):
   starttime=time.perf_counter();c=http.client.HTTPConnection("127.0.0.1",port,timeout=5)
   try:
    c.request("GET",path)
    r=c.getresponse();raw=r.read()
    check(r.status==200 and raw==assets[path],(path,r.status,len(raw)))
    return (time.perf_counter()-starttime)*1000
   finally:c.close()
  def request(path,want,body=None):
   starttime=time.perf_counter();c=http.client.HTTPConnection("127.0.0.1",port,timeout=5)
   try:
    data=None if body is None else json.dumps(body,ensure_ascii=False).encode()
    h={} if body is None else {"Content-Type":"application/json","Origin":origin}
    c.request("GET" if data is None else "POST",path,data,h)
    r=c.getresponse();raw=r.read()
    check(r.status==200 and json.loads(raw)==want,(path,r.status,raw[:300],want))
    return (time.perf_counter()-starttime)*1000
   finally:c.close()
  titles=[f"load-slot-{i} 🌊 <literal>" for i in range(1,9)]
  states=[2 if i%2 else 1 for i in range(1,9)]
  expected_summary={"total":8,"pending":states.count(1),"completed":states.count(2),"states":states}
  def verify():
   request("/summary/0",expected_summary)
   for i,title in enumerate(titles,1):
    request(f"/todo/{i}",title);request(f"/state/{i}",states[i-1])
  def snapshot(db):
   payload=(db/"todos.terndb").read_bytes()
   check(payload[:8]==b"TERNDB1\0" and hashlib.sha256(payload[40:]).digest()==payload[8:40],"invalid snapshot")
   raw=root/"inspect.sqlite";raw.write_bytes(payload[40:])
   with sqlite3.connect(f"file:{raw}?mode=ro",uri=True) as s:
    check(s.execute("pragma integrity_check").fetchone()==("ok",),"SQLite integrity failure")
    exact=s.execute("select id,title,done from todos order by id").fetchall()
   check(exact==[(i,titles[i-1],states[i-1]-1) for i in range(1,9)],exact)
   return hashlib.sha256(payload).hexdigest()
  try:
   proc=start(4)
   # Eight disjoint slots, actual parallel writes and completion transitions.
   with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
    list(pool.map(lambda i:request(f"/todo/{i}",titles[i-1],{"text":titles[i-1]}),range(1,9)))
    list(pool.map(lambda i:request(f"/state/{i}",states[i-1],{"action":1 if states[i-1]==2 else 2}),range(1,9)))
   verify();stop(proc);proc=None;report["initial_acknowledged_writes"]=16
   initial_digest=snapshot(store)
   for w in workers:
    for n in clients:
     proc=start(w);verify();report["successful_restarts"]+=1
     metrics=[];quit=threading.Event()
     def sampler():
      while not quit.wait(.02):
       metrics.append(metric(proc.pid))
     t=threading.Thread(target=sampler,daemon=True);t.start()
     r0,ticks0=metric(proc.pid);begin=time.perf_counter()
     def job(i):
      slot=i%8+1
      if A.asset_mix and i%2==0:return request_asset(tuple(assets)[(i//2)%len(assets)])
      if i%3==0:return request(f"/todo/{slot}",titles[slot-1])
      if i%3==1:return request(f"/state/{slot}",states[slot-1])
      return request("/summary/0",expected_summary)
     try:
      with concurrent.futures.ThreadPoolExecutor(max_workers=n) as pool:lat=list(pool.map(job,range(A.requests)))
     finally:
      quit.set();t.join(timeout=2)
     elapsed=time.perf_counter()-begin;r1,ticks1=metric(proc.pid)
     rss=max([r0,r1]+[v[0] for v in metrics])
     cpu=(ticks1-ticks0)/os.sysconf("SC_CLK_TCK")
     verify();stop(proc);proc=None
     check(snapshot(store)==initial_digest,"read matrix mutated acknowledged data")
     report["matrix"].append({"workers":w,"clients":n,"requests":len(lat),"errors":0,
       "elapsed_seconds":round(elapsed,4),"requests_per_second":round(len(lat)/elapsed,2),
       "p50_ms":percent(lat,.5),"p95_ms":percent(lat,.95),"p99_ms":percent(lat,.99),
       "server_cpu_seconds":round(cpu,4),"peak_server_rss_bytes":rss,
       "store_bytes":sum(p.stat().st_size for p in store.iterdir() if p.is_file())})
     save(report)
   archive=backups/"todos.terndb"
   cmd([CLI,"db","backup","todos","--from",store,"-o",archive])
   cmd([CLI,"db","restore","todos","--from",archive,"--to",restored])
   check(snapshot(restored)==initial_digest,"restored store differs")
   proc=start(4,restored);verify();stop(proc);proc=None;report["successful_restarts"]+=1
   check(snapshot(store)==snapshot(restored)==initial_digest,"final store mismatch")
   proc=start(4,store,rollback);verify();stop(proc);proc=None;report["successful_restarts"]+=1
   check(snapshot(store)==initial_digest,"rollback changed acknowledged data")
   report["rollback_compatible_exact"]=True
   report["backup_restore_exact"]=True;report["final_snapshot_sha256"]=initial_digest
  finally:
   if proc is not None and proc.poll() is None:proc.kill();proc.wait()
 report["status"]="pass";report["finished_utc"]=utc();save(report)
except BaseException as e:
 report["status"]="fail";report["errors"]+=1;report["failure"]=str(e)[:1000];report["finished_utc"]=utc();save(report);raise
print(json.dumps({"status":report["status"],"matrix_cells":len(report["matrix"]),"requests":sum(x["requests"] for x in report["matrix"]),"errors":report["errors"],"backup_restore_exact":report.get("backup_restore_exact")},indent=2))
