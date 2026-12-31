#!/usr/bin/env python3
"""Create independent, immutable checkpoint ZIP of a verified frozen soak run."""
import argparse,hashlib,json,pathlib,stat,zipfile
p=argparse.ArgumentParser(description=__doc__)
p.add_argument("--root",type=pathlib.Path,required=True)
p.add_argument("--run-id",required=True)
p.add_argument("--freeze-sha256",required=True)
p.add_argument("--output",type=pathlib.Path,required=True)
p.add_argument("--monitor-json",type=pathlib.Path,required=True)
p.add_argument("--include-binary",action="store_true")
a=p.parse_args();root=a.root.resolve(strict=True);out=a.output
def require(ok,detail):
 if not ok:raise RuntimeError(detail)
def sha(b):return hashlib.sha256(b).hexdigest()
freeze=(root/"freeze.json").read_bytes();cfg=json.loads(freeze)
report_data=(root/"report.json").read_bytes();report=json.loads(report_data)
monitor_data=a.monitor_json.read_bytes();monitor=json.loads(monitor_data)
require(sha(freeze)==a.freeze_sha256==report["freeze_sha256"]==monitor["freeze_sha256"],"freeze identity mismatch")
require(cfg["run_id"]==report["run_id"]==monitor["run_id"]==a.run_id,"run identity mismatch")
binary=(root/"todo-frozen").read_bytes();require(sha(binary)==cfg["binary_sha256"]==report["binary_sha256"],"binary mismatch")
require(monitor["elapsed_seconds"]<=report.get("elapsed_seconds",0) and monitor["requests"]<=report["requests"],"monitor checkpoint exceeds report")
seq=report["sample_sequence"];samples=[]
samplefile=root/"samples.jsonl"
if samplefile.exists():
 raw=samplefile.read_bytes()
 if not raw.endswith(b"\n"):raw=raw[:raw.rfind(b"\n")+1] if b"\n" in raw else b""
 samples=raw.splitlines()[:seq]
require(len(samples)==seq,"missing published samples")
for i,b in enumerate(samples,1):
 j=json.loads(b);require(j["sequence"]==i and j["run_id"]==a.run_id and j["boot_id"]==report["boot_id"],"sample identity mismatch")
events=[]
if (root/"restarts.jsonl").exists():
 raw=(root/"restarts.jsonl").read_bytes()
 if not raw.endswith(b"\n"):raw=raw[:raw.rfind(b"\n")+1] if b"\n" in raw else b""
 events=[b for b in raw.splitlines() if json.loads(b)["requests"]<=report["requests"]]
files={"freeze.json":freeze,"freeze.sha256":(root/"freeze.sha256").read_bytes(),"report.json":report_data,
       "samples.jsonl":b"".join(b+b"\n" for b in samples),"restarts.jsonl":b"".join(b+b"\n" for b in events),
       "monitor.json":monitor_data}
if cfg.get("runner_sha256"):
 runner=(root/"runner.py").read_bytes();require(sha(runner)==cfg["runner_sha256"],"runner mismatch")
 files["runner.py"]=runner
if a.include_binary:
 files["todo-frozen"]=binary
 for name,digest in cfg["fixture_sha256s"].items():
  relative=pathlib.PurePosixPath(name);require(not relative.is_absolute() and ".." not in relative.parts,"unsafe frozen fixture path")
  f=root/"fixture"/relative;require(not f.is_symlink() and f.is_file(),"frozen fixture path missing")
  data=f.read_bytes();require(sha(data)==digest,"fixture changed");files["fixture/"+name]=data
manifest="".join(f"{sha(b)}  {n}\n" for n,b in sorted(files.items()))
files["SHA256SUMS"]=manifest.encode()
require(not out.exists() and not out.is_symlink(),"new checkpoint filename required")
with zipfile.ZipFile(out,"x",zipfile.ZIP_DEFLATED,compresslevel=9) as z:
 for n,b in sorted(files.items()):
  i=zipfile.ZipInfo(n,date_time=(2026,1,1,0,0,0));i.create_system=3;i.external_attr=(stat.S_IFREG|(0o755 if n=="todo-frozen" else 0o644))<<16
  z.writestr(i,b,compress_type=zipfile.ZIP_DEFLATED,compresslevel=9)
with zipfile.ZipFile(out) as z:
 require(z.testzip() is None and all(z.read(n)==b for n,b in files.items()),"checkpoint validation failed")
print(json.dumps({"run_id":a.run_id,"samples":seq,"requests":report["requests"],"elapsed_seconds":report.get("elapsed_seconds",0),
                  "status":report["status"],"bytes":out.stat().st_size,"sha256":sha(out.read_bytes()),"includes_binary":a.include_binary}))
