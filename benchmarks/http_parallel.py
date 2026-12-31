#!/usr/bin/env python3
"""Real bounded concurrent loopback requests against compiled TernScript."""
import argparse
import concurrent.futures
import http.client
import json
import os
import pathlib
import socket
import subprocess
import tempfile
import time

ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
p=argparse.ArgumentParser(description=__doc__)
p.add_argument("--clients",type=int,default=32)
p.add_argument("--per-client",type=int,default=128)
p.add_argument("--workers",default="1,4,8")
args=p.parse_args()
if not(1<=args.clients<=32 and 1<=args.per_client<=128):
    p.error("clients 1..32, per-client 1..128")
parts=args.workers.split(",")
if not parts or len(parts)>8 or len(set(parts))!=len(parts) or any(x not in "12345678" or len(x)!=1 for x in parts):
    p.error("workers must be unique comma-separated integers 1..8")
total=args.clients*args.per_client
with socket.socket() as s:
    s.bind(("127.0.0.1",0));port=s.getsockname()[1]
base={k:v for k,v in os.environ.items() if not k.startswith("TERN_")}
results=[]
with tempfile.TemporaryDirectory() as tmp:
    root=pathlib.Path(tmp);source=root/"main.tern";exe=root/"server"
    original=(ROOT/"examples/benchmark_server/main.tern").read_text()
    source.write_text(original.replace("8112,4096",f"{port},{total}"))
    (root/"ternscript.toml").write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{port}"]\n')
    subprocess.run([CLI,"build",source,"--profile","size","-o",exe],check=True,stdout=subprocess.DEVNULL)
    for count in parts:
        env={**base,"TERN_ALLOW_LISTEN":f"127.0.0.1:{port}","TERN_HTTP_WORKERS":count}
        with (root/"server.log").open("w+") as log:
            proc=subprocess.Popen([exe],env=env,stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=log,text=True)
            try:
                until=time.monotonic()+10
                while time.monotonic()<until:
                    if proc.poll() is not None or "listening" in (root/"server.log").read_text():break
                    time.sleep(.01)
                assert proc.poll() is None and "listening" in (root/"server.log").read_text()
                def client(worker):
                    lat=[];errors=0
                    con=http.client.HTTPConnection("127.0.0.1",port,timeout=10)
                    try:
                        for i in range(args.per_client):
                            ident=worker*args.per_client+i;start=time.perf_counter()
                            try:
                                con.request("GET",f"/bench/{ident}")
                                response=con.getresponse()
                                if response.status!=200 or json.loads(response.read())!={"id":ident,"checksum":ident%97}:
                                    raise ValueError("incorrect response")
                                lat.append((time.perf_counter()-start)*1000)
                            except Exception:
                                errors+=1;con.close()
                    finally:con.close()
                    return lat,errors
                start=time.perf_counter()
                with concurrent.futures.ThreadPoolExecutor(max_workers=args.clients) as pool:
                    runs=list(pool.map(client,range(args.clients)))
                elapsed=time.perf_counter()-start
                latency=sorted(x for times,_ in runs for x in times)
                errors=sum(n for _,n in runs)
                drained=False
                if errors==0:
                    stdout,_=proc.communicate(timeout=10)
                    drained=proc.returncode==0 and stdout=="0\n"
                def q(p):return round(latency[int((len(latency)-1)*p)],3) if latency else None
                results.append({"transport_workers":int(count),"clients":args.clients,"requests":total,"ok":len(latency),"errors":errors,"drained_exact_cap":drained,"elapsed_s":round(elapsed,4),"successful_requests_per_sec":round(len(latency)/elapsed,2),"p50_ms":q(.5),"p95_ms":q(.95),"p99_ms":q(.99),"executable_bytes":exe.stat().st_size})
            finally:
                if proc.poll() is None:proc.kill();proc.wait()
print(json.dumps({"scope":"local loopback HTTP/1.1 typed response, bounded transport workers, serial application callbacks, no TLS/DB; not production load or soak evidence","results":results},indent=2))
if any(x["errors"] or x["ok"]!=total or not x["drained_exact_cap"] for x in results):raise SystemExit(1)
