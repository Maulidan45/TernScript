#!/usr/bin/env python3
"""Bounded single-process local Todo pressure test; not official soak."""
import argparse
import concurrent.futures
import hashlib
import http.client
import json
import os
import pathlib
import shutil
import socket
import sqlite3
import subprocess
import time

from frozen_soak import cmd, process_rss, process_start_ticks, sha, sync_json

P = argparse.ArgumentParser(description=__doc__)
P.add_argument("--seconds", type=int, default=60, choices=(60,120,180,300,600))
P.add_argument("--root", type=pathlib.Path, required=True)
P.add_argument("--cli", type=pathlib.Path, required=True)
P.add_argument("--runtime", type=pathlib.Path, required=True)
a = P.parse_args()
repo = pathlib.Path(__file__).resolve().parents[1]
a.root = pathlib.Path(os.path.abspath(a.root))
assert a.root.parent == a.root.parent.resolve(strict=True)
a.root.mkdir(mode=0o700)
fixture=a.root/"fixture"
shutil.copytree(repo/"examples/todo",fixture)
with socket.socket() as s:
    s.bind(("127.0.0.1",0));port=s.getsockname()[1]
backend=fixture/"server.tern"
original=backend.read_text()
assert original.count("8110,1000")==1
backend.write_text(original.replace("8110,1000",f"{port},500000000"))
manifest=fixture/"ternscript.toml"
manifest.write_text(manifest.read_text().replace("8110",str(port)))
(fixture/"ui/contracts.json").write_text(cmd([a.cli,"contracts",backend]))
binary=a.root/"todo"
cmd([a.cli,"build-app",fixture,"-o",binary],{**os.environ,"TERN_FULL_LIB":str(a.runtime.resolve())})
store=a.root/"store";store.mkdir(mode=0o700)
env={"PATH":"/nonexistent","LANG":"C.UTF-8","TERN_ALLOW_EMBEDDED_UI":"loopback",
     "TERN_ALLOW_LISTEN":f"127.0.0.1:{port}","TERN_ALLOW_DB_STORE":"todos",
     "TERN_DB_STORE_DIR":str(store),"TERN_HTTP_HANDLER_FUEL":"20000",
     "TERN_HTTP_GRACEFUL":"1","TERN_HTTP_LONG_RUN":"1","TERN_HTTP_WORKERS":"4"}
report={"status":"starting","scope":"single process, local synthetic SQLite app, no restarts or public traffic",
        "seconds_requested":a.seconds,"version":cmd([a.cli,"--version"]).strip(),
        "binary_sha256":sha(binary),"runtime_sha256":sha(a.runtime.resolve()),
        "clients":32,"workers":4,"requests":0,"errors":0,"restarts":0,"samples":[]}
sync_json(a.root/"report.json",report)
states=[0]*8;titles=[""]*8
log=(a.root/"server.log").open("w")
proc=subprocess.Popen([binary],env=env,stdout=log,stderr=log)
log.close()
def ask(path,want,body=None):
    c=http.client.HTTPConnection("127.0.0.1",port,timeout=5)
    started=time.monotonic()
    try:
        data=None if body is None else json.dumps(body,ensure_ascii=False).encode()
        c.request("GET" if data is None else "POST",path,data,{"Connection":"close",**({} if data is None else {"Content-Type":"application/json","Origin":f"http://127.0.0.1:{port}"})})
        r=c.getresponse();raw=r.read()
        assert r.status==200 and json.loads(raw)==want,(path,r.status,raw[:200],want)
        return (time.monotonic()-started)*1000
    finally:c.close()
def request(path,want,body=None):
    ms=ask(path,want,body);report["requests"]+=1;return ms
def summary():
    request("/summary/0",{"total":sum(x>0 for x in states),"pending":states.count(1),"completed":states.count(2),"states":states})
try:
    until=time.monotonic()+10
    while time.monotonic()<until and proc.poll() is None:
        if "listening" in (a.root/"server.log").read_text():break
        time.sleep(.02)
    else:raise RuntimeError("service failed to listen")
    proc_ticks=process_start_ticks(proc.pid)
    report.update(status="running",server_pid=proc.pid,server_start_ticks=proc_ticks)
    started=time.monotonic();sample_at=started
    cycles=0;sample_lat=[];peak=0;initial=process_rss(proc.pid)
    report["initial_rss_bytes"]=initial
    with concurrent.futures.ThreadPoolExecutor(max_workers=32) as pool:
        while time.monotonic()-started<a.seconds:
            assert proc.poll() is None and process_start_ticks(proc.pid)==proc_ticks
            i=cycles%8;slot=i+1;title=f"beta-{cycles} 🌊 <literal>"
            request(f"/todo/{slot}",title,{"text":title});titles[i]=title
            if states[i]==0:states[i]=1
            action=2 if states[i]==2 else 1;states[i]=1 if action==2 else 2
            request(f"/state/{slot}",states[i],{"action":action})
            if cycles%5==4:
                request(f"/state/{slot}",0,{"action":3});states[i]=0;titles[i]=""
            items=[(f"/todo/{j%8+1}",titles[j%8]) if j%2==0 else (f"/state/{j%8+1}",states[j%8]) for j in range(128)]
            for ms in pool.map(lambda x:ask(*x),items):
                report["requests"]+=1;sample_lat.append(ms)
            cycles+=1;summary()
            rss=process_rss(proc.pid);peak=max(peak,rss)
            assert rss<=32*1024*1024, rss
            if time.monotonic()-sample_at>=10:
                sample_at=time.monotonic();ordered=sorted(sample_lat)
                report["samples"].append({"seconds":round(sample_at-started,3),"requests":report["requests"],"rss_bytes":rss,"sample_p95_ms":round(ordered[int((len(ordered)-1)*.95)],4)})
                sample_lat.clear();sync_json(a.root/"report.json",report)
    summary()
    for i in range(8):
        request(f"/todo/{i+1}",titles[i]);request(f"/state/{i+1}",states[i])
    assert proc.poll() is None and process_start_ticks(proc.pid)==proc_ticks
    elapsed=time.monotonic()-started
    assert elapsed>=a.seconds and report["requests"]>10000
    proc.terminate();proc.wait(timeout=10)
    assert proc.returncode==0
    data=(store/"todos.terndb").read_bytes()
    assert data[:8]==b"TERNDB1\0" and hashlib.sha256(data[40:]).digest()==data[8:40]
    raw=a.root/"inspect.sqlite";raw.write_bytes(data[40:])
    with sqlite3.connect(f"file:{raw}?mode=ro",uri=True) as db:
        assert db.execute("pragma integrity_check").fetchone()==("ok",)
        assert db.execute("select id,title,done from todos order by id").fetchall()==[(i+1,titles[i],states[i]-1) for i in range(8) if states[i]]
    assert sha(binary)==report["binary_sha256"]
    report.update(status="pass",elapsed_seconds=round(elapsed,3),peak_rss_bytes=peak,cycles=cycles,exact_final_snapshot=True,final_snapshot_sha256=hashlib.sha256(data).hexdigest(),continuous_server_pid=proc.pid,graceful_exit=True)
except BaseException as e:
    report.update(status="fail",errors=1,failure=str(e)[:500])
    raise
finally:
    if proc.poll() is None:proc.kill();proc.wait()
    sync_json(a.root/"report.json",report)
print(json.dumps(report,indent=2))
