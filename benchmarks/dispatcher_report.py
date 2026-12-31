#!/usr/bin/env python3
"""Summarize verified repeated local dispatcher benchmark results."""
import argparse
import json
import pathlib
import statistics

p=argparse.ArgumentParser(description=__doc__)
p.add_argument("directory",type=pathlib.Path,nargs="?",default=pathlib.Path(__file__).resolve().parent/"dispatcher-comparison")
p.add_argument("--clients",type=int,default=32)
p.add_argument("--per-client",type=int,default=128)
args=p.parse_args()
assert 1<=args.clients<=32 and 1<=args.per_client<=128
total=args.clients*args.per_client
rows={}
for label in ["baseline","candidate"]:
    files=sorted(args.directory.glob(f"{label}-*.json"))
    assert len(files)>=3,f"Require at least three {label} trials"
    samples={1:[],4:[],8:[]}
    for f in files:
        report=json.loads(f.read_text())
        assert len(report["results"])==3
        assert {x["transport_workers"] for x in report["results"]}=={1,4,8}
        for x in report["results"]:
            assert x["clients"]==args.clients and x["requests"]==total
            assert x["ok"]==total and x["errors"]==0 and x["drained_exact_cap"] is True
            samples[x["transport_workers"]].append(x)
    rows[label]=samples

def stats(samples):
    throughput=[x["successful_requests_per_sec"] for x in samples]
    latency=[x["p95_ms"] for x in samples]
    return {
        "trials":len(samples),
        "verified_responses":sum(x["ok"] for x in samples),
        "req_per_sec_samples":throughput,
        "p95_ms_samples":latency,
        "median_req_per_sec":round(statistics.median(throughput),2),
        "median_trial_p95_ms":round(statistics.median(latency),3),
    }
out=[]
for worker in [1,4,8]:
    baseline=stats(rows["baseline"][worker]); candidate=stats(rows["candidate"][worker])
    assert baseline["trials"]==candidate["trials"]
    out.append({"workers":worker,"baseline":baseline,"candidate":candidate,
        "median_throughput_change_pct":round((candidate["median_req_per_sec"]/baseline["median_req_per_sec"]-1)*100,2),
        "median_trial_p95_change_pct":round((candidate["median_trial_p95_ms"]/baseline["median_trial_p95_ms"]-1)*100,2)})
print(json.dumps({"scope":f"single local host, {args.clients} Python clients, {total} verified requests/trial, no TLS/DB, serial app callbacks; workers=1 unchanged control, repeated medians not controlled production benchmark","results":out},indent=2))
