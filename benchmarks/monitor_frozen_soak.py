#!/usr/bin/env python3
"""Read-only verification of a frozen soak report and its actual live process."""
import argparse
import datetime
import hashlib
import json
import pathlib
import time
import os

p=argparse.ArgumentParser(description=__doc__)
p.add_argument("--root",required=True,type=pathlib.Path)
p.add_argument("--run-id",required=True)
p.add_argument("--freeze-sha256",required=True)
p.add_argument("--heartbeat-max-seconds",type=int,default=180)
p.add_argument("--wait-heartbeat-seconds",type=int,default=0,help="cross-namespace wait; default sample interval plus 10 seconds")
a=p.parse_args();root=a.root.resolve(strict=True)
def require(ok,detail):
    if not ok:raise RuntimeError(detail)
def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()
def process_start_ticks(pid):
    return int(pathlib.Path(f"/proc/{pid}/stat").read_text().rsplit(")",1)[1].split()[19])
cfg=json.loads((root/"freeze.json").read_text())
report=json.loads((root/"report.json").read_text())
method="final report"
local_namespace=os.readlink("/proc/self/ns/pid")
if report["status"]=="running" and report.get("pid_namespace")!=local_namespace:
    # Executor calls may run in different Linux PID namespaces. Missing
    # /proc/<pid> in the observer is NOT proof that the harness stopped.
    # Observe two distinct atomic reports instead, independently checking
    # that the same run really advances its heartbeat and counters.
    previous=report
    require(previous["run_id"]==a.run_id and previous["freeze_sha256"]==a.freeze_sha256,"unexpected run")
    wait=a.wait_heartbeat_seconds or (cfg["sample_seconds"]+10)
    require(1<=wait<=180,"heartbeat wait outside bounds")
    deadline=time.monotonic()+wait
    while time.monotonic()<deadline:
        time.sleep(.5)
        latest=json.loads((root/"report.json").read_text())
        require(latest["run_id"]==previous["run_id"] and latest["boot_id"]==previous["boot_id"] and latest.get("pid_namespace")==previous.get("pid_namespace"),"harness identity changed")
        if latest["status"]!="running" or latest["sample_sequence"]>previous["sample_sequence"]:
            report=latest;break
    else:raise RuntimeError("cross-namespace heartbeat did not advance")
    require(report["requests"]>=previous["requests"] and report.get("elapsed_seconds",0)>=previous.get("elapsed_seconds",0),"live counters decreased")
    method="cross-namespace advancing heartbeat"
require(sha(root/"freeze.json")==a.freeze_sha256==report["freeze_sha256"],"freeze digest mismatch")
require(cfg["run_id"]==a.run_id==report["run_id"],"run ID mismatch")
require(sha(root/"todo-frozen")==cfg["binary_sha256"]==report["binary_sha256"],"binary changed")
fixture=root/"fixture";actual={}
for f in sorted(fixture.rglob("*")):
    require(not f.is_symlink(),"frozen fixture symlink")
    if f.is_file():actual[str(f.relative_to(fixture))]=sha(f)
require(actual==cfg["fixture_sha256s"],"frozen fixture changed")
require(cfg["duration_seconds"]==report["duration_seconds"] and cfg["mode"]==report["mode"],"mode/duration mismatch")
if cfg["mode"] in ("stress1h","stress_rehearsal"):
    require(sha(root/"runner.py")==cfg["runner_sha256"],"frozen runner changed")
    require(cfg["workers"]==4 and cfg["clients"]==32 and cfg["burst"]==128 and cfg["cycle_interval_seconds"]==0,"invalid high-load profile")
    if cfg["mode"]=="stress1h":require(cfg["duration_seconds"]==3600 and cfg["minimum_requests"]==100000,"stress-hour duration/work floor changed")
samples=[]
if (root/"samples.jsonl").exists():
    # The live writer may be appending one final line; only accept complete
    # newline-terminated records. Report publication is atomic; exactly one
    # extra complete sample can precede publication of its matching report.
    raw=(root/"samples.jsonl").read_bytes()
    if not raw.endswith(b"\n"):raw=raw[:raw.rfind(b"\n")+1] if b"\n" in raw else b""
    for line in raw.splitlines():samples.append(json.loads(line))
last_request=0;last_mono=report.get("started_monotonic_seconds",0);last_elapsed=0
for n,s in enumerate(samples,1):
    require(s["sequence"]==n and s["run_id"]==a.run_id and s["boot_id"]==report["boot_id"],"sample sequence/run/boot mismatch")
    require(s["requests"]>=last_request and s["monotonic_seconds"]>=last_mono and s["elapsed_seconds"]>=last_elapsed,"sample continuity decreased")
    require(abs((s["monotonic_seconds"]-report["started_monotonic_seconds"])-s["elapsed_seconds"])<=0.01,"sample elapsed disagrees with monotonic clock")
    require(abs((s["boottime_seconds"]-report["started_boottime_seconds"])-s["elapsed_seconds"])<=cfg["max_suspend_delta_seconds"]+0.01,"sample boottime continuity failure")
    require(s["elapsed_seconds"]-last_elapsed<=cfg["sample_seconds"]+cfg["max_continuity_gap_seconds"],"sample gap exceeds declared tolerance")
    last_request=s["requests"];last_mono=s["monotonic_seconds"];last_elapsed=s["elapsed_seconds"]
published=report["sample_sequence"]
require(len(samples) in (published,published+1),"missing sample or publication mismatch")
if published:
    previous=samples[published-1]["requests"]
    require(previous==report["requests"] if report["status"] in ("running","pass") else previous<=report["requests"],"published counter differs")
if report["status"]=="running":
    require(report["boot_id"]==pathlib.Path("/proc/sys/kernel/random/boot_id").read_text().strip(),"host rebooted")
    if report.get("pid_namespace")==local_namespace:
        require(process_start_ticks(report["pid"])==report["pid_start_ticks"],"harness process missing or changed")
        method="same-namespace process identity"
    else:
        require(method=="cross-namespace advancing heartbeat","cross-namespace liveness not verified")
    heartbeat=datetime.datetime.fromisoformat(report["heartbeat_utc"]).timestamp()
    age=time.time()-heartbeat
    require(-5<=age<=a.heartbeat_max_seconds,"heartbeat is stale or future-clock invalid")
    require(report["errors"]==0 and time.monotonic()>=report["started_monotonic_seconds"],"live continuity/error check failed")
    state="verified_running"
elif report["status"]=="pass":
    require(published>0 and report["errors"]==0 and report["exact_final_snapshot"] and report["elapsed_seconds"]>=cfg["duration_seconds"],"invalid pass state")
    if cfg["mode"]=="official72h":
        require(cfg["duration_seconds"]==259200,"reduced official duration")
        state="verified_official_complete"
    elif cfg["mode"]=="stress1h":
        require(report["requests"]>=cfg["minimum_requests"],"minimum stress requests not reached")
        state="verified_stress_hour_complete"
    else:state="rehearsal_complete"
else:
    state=report["status"]
print(json.dumps({"state":state,"verification_method":method,"mode":cfg["mode"],"run_id":a.run_id,"candidate":cfg["candidate"],"freeze_sha256":a.freeze_sha256,
                  "samples":published,"elapsed_seconds":report.get("elapsed_seconds",0),"duration_seconds":cfg["duration_seconds"],
                  "requests":report["requests"],"errors":report["errors"],"successful_restarts":report["successful_restarts"],
                  "peak_server_rss_bytes":report["peak_server_rss_bytes"],"peak_store_bytes":report["peak_store_bytes"],
                  "heartbeat_utc":report.get("heartbeat_utc"),"expected_end_utc":report.get("expected_end_utc"),
                  "failure":report.get("failure")},indent=2))
