#!/usr/bin/env python3
"""Real frozen artifact rehearsal: live monitor, exact final state and fail-closed identity."""
import json,os,pathlib,subprocess,sys,tempfile,time

ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
LIB=pathlib.Path(os.environ.get("TERN_TEST_COMPACT_FULL",ROOT/"target/compact/libtern_full.a")).resolve()
checks=0
def check(ok,detail=None):
 global checks
 assert ok,detail
 checks+=1
def call(*args,success=True):
 r=subprocess.run([str(a) for a in args],capture_output=True,text=True,timeout=90)
 check((r.returncode==0)==success,(r.args,r.stdout,r.stderr))
 return r
with tempfile.TemporaryDirectory(prefix="tern-freeze-rehearsal-") as d:
 root=pathlib.Path(d)/"frozen"
 runner=ROOT/"benchmarks/frozen_soak.py";monitor=ROOT/"benchmarks/monitor_frozen_soak.py"
 call(sys.executable,runner,"prepare","--source-root",ROOT,"--cli",CLI,"--runtime-archive",LIB,"--root",root,"--candidate","test-rehearsal","--rehearsal-seconds",10)
 cfg=json.loads((root/"freeze.json").read_text());digest=(root/"freeze.sha256").read_text().strip()
 check(cfg["mode"]=="rehearsal" and cfg["duration_seconds"]==10)
 proc=subprocess.Popen([sys.executable,str(runner),"run","--root",str(root)],stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
 try:
  deadline=time.monotonic()+8
  while time.monotonic()<deadline and proc.poll() is None:
   if (root/"report.json").exists() and json.loads((root/"report.json").read_text()).get("sample_sequence",0)>0:break
   time.sleep(.1)
  live=json.loads(call(sys.executable,monitor,"--root",root,"--run-id",cfg["run_id"],"--freeze-sha256",digest).stdout)
  check(live["state"]=="verified_running" and live["mode"]=="rehearsal",live)
  out,err=proc.communicate(timeout=40);check(proc.returncode==0,(out,err))
  finish=json.loads(call(sys.executable,monitor,"--root",root,"--run-id",cfg["run_id"],"--freeze-sha256",digest).stdout)
  check(finish["state"]=="rehearsal_complete" and finish["errors"]==0 and finish["elapsed_seconds"]>=10 and finish["successful_restarts"]>=2,finish)
  call(sys.executable,monitor,"--root",root,"--run-id","wrong-run","--freeze-sha256",digest,success=False)
  call(sys.executable,monitor,"--root",root,"--run-id",cfg["run_id"],"--freeze-sha256","0"*64,success=False)
  call(sys.executable,runner,"run","--root",root,success=False)
  asset=root/"fixture/ui/style.css";previous=asset.read_bytes()
  asset.write_bytes(previous+b"\n/* rehearsal tamper */")
  call(sys.executable,monitor,"--root",root,"--run-id",cfg["run_id"],"--freeze-sha256",digest,success=False)
  asset.write_bytes(previous)
  call(sys.executable,monitor,"--root",root,"--run-id",cfg["run_id"],"--freeze-sha256",digest)
 finally:
  if proc.poll() is None:proc.kill();proc.wait()
print(f"PASS {checks} frozen artifact rehearsal/monitor identity/continuity/exact state checks; NOT the official 72-hour soak.")
