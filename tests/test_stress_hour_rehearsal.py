#!/usr/bin/env python3
"""Bounded high-load rehearsal is distinct from 1-hour and 72-hour certification."""
import hashlib,json,os,pathlib,subprocess,sys,tempfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
LIB=pathlib.Path(os.environ.get("TERN_TEST_COMPACT_FULL",ROOT/"target/compact/libtern_full.a")).resolve()
RUNNER=ROOT/"benchmarks/frozen_soak.py"
MONITOR=ROOT/"benchmarks/monitor_frozen_soak.py"
def run(*args,ok=True):
 r=subprocess.run([str(a) for a in args],capture_output=True,text=True,timeout=90)
 assert (r.returncode==0)==ok,(r.stdout,r.stderr)
 return r
with tempfile.TemporaryDirectory(prefix="tern-stress-rehearsal-") as d:
 root=pathlib.Path(d)/"frozen"
 common=[sys.executable,RUNNER,"prepare","--source-root",ROOT,"--cli",CLI,"--runtime-archive",LIB,"--root",root,"--candidate","uncommitted-rehearsal"]
 run(*common,"--stress-hour",ok=False)
 assert not root.exists()
 run(*common,"--stress-rehearsal-seconds",10)
 cfg=json.loads((root/"freeze.json").read_text());digest=(root/"freeze.sha256").read_text().strip()
 assert cfg["mode"]=="stress_rehearsal" and cfg["duration_seconds"]==10
 assert (cfg["workers"],cfg["clients"],cfg["burst"],cfg["cycle_interval_seconds"])==(4,32,128,0)
 assert hashlib.sha256((root/"runner.py").read_bytes()).hexdigest()==cfg["runner_sha256"]
 run(sys.executable,root/"runner.py","run","--root",root)
 monitor=[sys.executable,MONITOR,"--root",root,"--run-id",cfg["run_id"],"--freeze-sha256",digest]
 report=json.loads(run(*monitor).stdout)
 assert report["state"]=="rehearsal_complete" and report["mode"]=="stress_rehearsal"
 assert report["elapsed_seconds"]>=10 and report["requests"]>128 and report["errors"]==0
 with (root/"runner.py").open("a") as f:f.write("\n# tamper\n")
 run(*monitor,ok=False)
 print("PASS high-concurrency rehearsal",json.dumps(report))
