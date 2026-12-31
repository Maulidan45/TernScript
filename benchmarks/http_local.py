#!/usr/bin/env python3
"""Narrow local HTTP/1.1 benchmark: typed numeric path, JSON response, concurrency 8.
Not production evidence, excludes TLS, external network, database and load/soak certification."""
import concurrent.futures, http.client, json, os, pathlib, socket, statistics, subprocess, tempfile, time
ROOT=pathlib.Path(__file__).resolve().parents[1];CLI=ROOT/"target/release/ternscript"
workers=8;per_worker=100;total=workers*per_worker
with socket.socket() as s:
 s.bind(("127.0.0.1",0));port=s.getsockname()[1]
with tempfile.TemporaryDirectory() as d:
 p=pathlib.Path(d);source=p/"main.tern";exe=p/"api"
 source.write_text(f'use std.http\nfn item(id:Int)->Response=http.json_object_int(200,"id",id)\nprint(http.serve_api({port},"/items",item,{total}))')
 (p/"ternscript.toml").write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{port}"]\n')
 subprocess.run([CLI,"build",source,"--profile","size","-o",exe],check=True,stdout=subprocess.DEVNULL)
 env=os.environ.copy();env["TERN_ALLOW_LISTEN"]=f"127.0.0.1:{port}"
 proc=subprocess.Popen([exe],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
 try:
  assert "listening" in proc.stderr.readline()
  def work(worker):
   results=[];errors=0
   con=http.client.HTTPConnection("127.0.0.1",port,timeout=5)
   try:
    for i in range(per_worker):
     value=worker*per_worker+i;start=time.perf_counter()
     try:
      con.request("GET",f"/items/{value}");r=con.getresponse();body=r.read()
      if r.status!=200 or json.loads(body)!={"id":value}: raise ValueError("incorrect response")
      results.append((time.perf_counter()-start)*1000)
     except Exception:errors+=1; con.close()
   finally:con.close()
   return results,errors
  start=time.perf_counter()
  with concurrent.futures.ThreadPoolExecutor(max_workers=workers) as pool: runs=list(pool.map(work,range(workers)))
  duration=time.perf_counter()-start
  latency=sorted(x for a,_ in runs for x in a);errors=sum(e for _,e in runs)
  if errors==0:
   stdout,stderr=proc.communicate(timeout=5);assert proc.returncode==0 and stdout=="0\n",(stdout,stderr)
  def quant(p):return round(latency[min(len(latency)-1,int((len(latency)-1)*p))],3) if latency else None
  print(json.dumps({"scope":"loopback typed dynamic JSON HTTP/1.1; 8 local Python clients; no TLS/database; not production load test","requests":total,"concurrency":workers,"ok":len(latency),"errors":errors,"elapsed_s":round(duration,4),"successful_requests_per_sec":round(len(latency)/duration,2),"p50_ms":quant(.5),"p95_ms":quant(.95),"p99_ms":quant(.99),"api_executable_bytes":exe.stat().st_size},indent=2))
 finally:
  if proc.poll() is None:proc.kill();proc.wait()
