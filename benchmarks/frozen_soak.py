#!/usr/bin/env python3
"""Prepare and run a frozen local TernScript embedded Todo continuity soak.

Official mode is exactly 259200 seconds. Stress-hour is exactly 3600
seconds of concurrent local pressure, not an official soak. Rehearsals
can never certify either.
No recompilation or source edits during the timed run; only controlled server
restarts and synthetic local SQLite writes. Host/harness interruption fails.
"""
import argparse
import concurrent.futures
import datetime
import hashlib
import http.client
import json
import os
import pathlib
import re
import shutil
import signal
import socket
import sqlite3
import stat
import subprocess
import time
import uuid

DURATION=72*3600
STRESS_DURATION=3600
STRESS_MIN_REQUESTS=100_000

def require(ok, detail):
    if not ok:
        raise RuntimeError(detail)

def sha(path):
    h=hashlib.sha256()
    with path.open("rb") as f:
        for block in iter(lambda:f.read(1024*1024),b""):
            h.update(block)
    return h.hexdigest()

def utc(ts=None):
    return datetime.datetime.fromtimestamp(time.time() if ts is None else ts,datetime.timezone.utc).isoformat()

def sync_json(path,data):
    new=path.with_suffix(path.suffix+".tmp")
    with new.open("w") as f:
        json.dump(data,f,indent=2);f.write("\n");f.flush();os.fsync(f.fileno())
    os.replace(new,path)
    fd=os.open(path.parent,os.O_RDONLY|os.O_DIRECTORY)
    try:os.fsync(fd)
    finally:os.close(fd)

def append_json(path,data):
    with path.open("a") as f:
        f.write(json.dumps(data,separators=(",",":"))+"\n")
        f.flush();os.fsync(f.fileno())

def private_root(path):
    root=pathlib.Path(os.path.abspath(path))
    require(root==root.resolve(strict=True),"root may not traverse symlinks")
    m=root.stat()
    require(root.is_dir() and m.st_uid==os.geteuid() and stat.S_IMODE(m.st_mode)==0o700,"root must be private owner-only mode0700")
    return root

def files(root):
    out={}
    for x in sorted(root.rglob("*")):
        require(not x.is_symlink(),"frozen fixture symlink")
        if x.is_file():out[str(x.relative_to(root))]=sha(x)
    return out

def cmd(args,env=None):
    r=subprocess.run([str(a) for a in args],env=env,capture_output=True,text=True,timeout=120)
    require(r.returncode==0,(args,r.stdout,r.stderr))
    return r.stdout

def prepare(args):
    src=args.source_root.resolve(strict=True);cli=args.cli.resolve(strict=True);lib=args.runtime_archive.resolve(strict=True)
    root=pathlib.Path(os.path.abspath(args.root))
    require(root.parent==root.parent.resolve(strict=True) and not root.exists(),"choose new root in real directory")
    stress=args.stress_hour or args.stress_rehearsal_seconds is not None
    official=not stress and args.rehearsal_seconds is None
    snapshot_args=(args.source_archive,args.source_tree,args.source_archive_sha256)
    use_snapshot=any(x is not None for x in snapshot_args)
    require(not use_snapshot or (args.stress_hour and all(snapshot_args)),
            "source snapshot is only for stress-hour and requires archive/tree/SHA256")
    provenance=None
    if official or args.stress_hour:
        require(re.fullmatch(r"[a-f0-9]{40}",args.candidate) is not None,"fixed candidate requires exact full Git commit")
        if use_snapshot:
            from verify_source_snapshot import verify,verify_directory
            provenance=verify(args.source_archive,args.candidate,args.source_tree,args.source_archive_sha256)
            require(verify_directory(src)==args.source_tree,"source directory does not match verified Git tree")
        else:
            require(cmd(["git","-C",src,"rev-parse","HEAD"]).strip()==args.candidate and not cmd(["git","-C",src,"status","--porcelain"]).strip(),"source must be clean exact candidate")
            provenance={"commit":args.candidate,"tree_sha":cmd(["git","-C",src,"rev-parse","HEAD^{tree}"]).strip(),"scope":"clean exact Git checkout"}
        if official:expected="ternscript 0.1.0-alpha.79"
        else:
            version=re.search(r'^version\s*=\s*"([^"]+)"',(src/"tools/cli/Cargo.toml").read_text(),re.M)
            require(version is not None,"source CLI version missing")
            expected="ternscript "+version.group(1)
        require(cmd([cli,"--version"]).strip()==expected,"fixed candidate compiler version mismatch")
    mode="official72h" if official else "stress1h" if args.stress_hour else "stress_rehearsal" if stress else "rehearsal"
    duration=DURATION if official else STRESS_DURATION if args.stress_hour else args.stress_rehearsal_seconds if stress else args.rehearsal_seconds
    require(official or args.stress_hour or 10<=duration<=600,"rehearsal 10..600 seconds only")
    root.mkdir(mode=0o700)
    project=root/"fixture";shutil.copytree(src/"examples/todo",project)
    with socket.socket() as s:s.bind(("127.0.0.1",0));port=s.getsockname()[1]
    backend=project/"server.tern";backend.write_text(backend.read_text().replace("8110,1000",f"{port},10000"))
    manifest=project/"ternscript.toml";manifest.write_text(manifest.read_text().replace("8110",str(port)))
    (project/"ui/contracts.json").write_text(cmd([cli,"contracts",backend]))
    binary=root/"todo-frozen";cmd([cli,"build-app",project,"-o",binary],{**os.environ,"TERN_FULL_LIB":str(lib)})
    if use_snapshot:
        require(verify_directory(src)==args.source_tree,"source snapshot changed during preparation")
    config={"mode":mode,"duration_seconds":duration,"run_id":str(uuid.uuid4()),
      "candidate":args.candidate,"cli_version":cmd([cli,"--version"]).strip(),"cli_sha256":sha(cli),
      "runtime_sha256":sha(lib),"binary_sha256":sha(binary),"binary_size":binary.stat().st_size,
      "fixture_sha256s":files(project),"port":port,"workers":4,"clients":32 if stress else 8,"burst":128 if stress else 16,
      "cycle_interval_seconds":0 if stress else 1.0 if official else .05,
      "restart_seconds":300 if official or args.stress_hour else 5,
      "restart_connection_budget":9000,"max_continuity_gap_seconds":20,"max_suspend_delta_seconds":2,
      "max_clock_drift_seconds":5,"max_server_rss_bytes":32*1024*1024,"max_store_bytes":4*1024*1024+4096,
      "sample_seconds":30 if official or args.stress_hour else 2,"prepared_utc":utc(),"scope":"local synthetic loopback single-operator embedded Todo; not general production certification"}
    if provenance is not None:
        config["source_provenance"]=provenance
    if stress:
        runner= root/"runner.py"
        shutil.copyfile(pathlib.Path(__file__).resolve(),runner)
        config["runner_sha256"]=sha(runner)
        config["minimum_requests"]=STRESS_MIN_REQUESTS if args.stress_hour else 1
    sync_json(root/"freeze.json",config)
    (root/"freeze.sha256").write_text(sha(root/"freeze.json")+"\n")
    print(json.dumps({"root":str(root),"run_id":config["run_id"],"mode":config["mode"],"duration":duration,"freeze_sha256":sha(root/"freeze.json"),"binary_sha256":config["binary_sha256"]},indent=2))

def process_rss(pid):
    for line in pathlib.Path(f"/proc/{pid}/status").read_text().splitlines():
        if line.startswith("VmRSS:"):return int(line.split()[1])*1024
    raise RuntimeError("server RSS unavailable")

def process_start_ticks(pid):
    return int(pathlib.Path(f"/proc/{pid}/stat").read_text().rsplit(")",1)[1].split()[19])

def clock_sample():
    return time.monotonic(), time.clock_gettime(time.CLOCK_BOOTTIME), time.time()

def run(args):
    root=private_root(args.root)
    freeze=root/"freeze.json";freeze_hash=sha(freeze)
    require((root/"freeze.sha256").read_text().strip()==freeze_hash,"freeze manifest digest changed")
    cfg=json.loads(freeze.read_text())
    official=cfg["mode"]=="official72h"
    stress=cfg["mode"] in ("stress1h","stress_rehearsal")
    require((official and cfg["duration_seconds"]==DURATION and re.fullmatch(r"[a-f0-9]{40}",cfg["candidate"])) or
            (cfg["mode"]=="stress1h" and cfg["duration_seconds"]==STRESS_DURATION and re.fullmatch(r"[a-f0-9]{40}",cfg["candidate"])) or
            (cfg["mode"] in ("rehearsal","stress_rehearsal") and 10<=cfg["duration_seconds"]<=600),"invalid frozen mode/duration")
    if stress:
        require(cfg["workers"]==4 and cfg["clients"]==32 and cfg["burst"]==128 and cfg["cycle_interval_seconds"]==0,"invalid high-load profile")
        require(cfg["minimum_requests"]==(STRESS_MIN_REQUESTS if cfg["mode"]=="stress1h" else 1),"invalid minimum work")
        require(sha(pathlib.Path(__file__).resolve())==cfg["runner_sha256"],"runner code mismatch")
    require(not (root/"report.json").exists() and not (root/"store").exists(),"run root cannot be reused")
    binary=root/"todo-frozen";fixture=root/"fixture"
    def unchanged():
        require(sha(freeze)==freeze_hash and sha(binary)==cfg["binary_sha256"] and files(fixture)==cfg["fixture_sha256s"],"frozen artifact/config/fixture changed")
        if stress:require(sha(root/"runner.py")==cfg["runner_sha256"],"frozen runner changed")
    unchanged()
    store=root/"store";store.mkdir(mode=0o700)
    origin=f"http://127.0.0.1:{cfg['port']}"
    env={"PATH":"/nonexistent","LANG":"C.UTF-8","TERN_ALLOW_EMBEDDED_UI":"loopback",
         "TERN_ALLOW_LISTEN":f"127.0.0.1:{cfg['port']}","TERN_ALLOW_DB_STORE":"todos","TERN_DB_STORE_DIR":str(store),
         "TERN_HTTP_HANDLER_FUEL":"20000","TERN_HTTP_GRACEFUL":"1","TERN_HTTP_WORKERS":str(cfg["workers"])}
    report={"run_id":cfg["run_id"],"mode":cfg["mode"],"candidate":cfg["candidate"],"freeze_sha256":freeze_hash,
            "binary_sha256":cfg["binary_sha256"],"duration_seconds":cfg["duration_seconds"],"pid":os.getpid(),"pid_start_ticks":process_start_ticks(os.getpid()),"pid_namespace":os.readlink("/proc/self/ns/pid"),
            "boot_id":pathlib.Path("/proc/sys/kernel/random/boot_id").read_text().strip(),
            "status":"starting","requests":0,"errors":0,"cycles":0,"successful_restarts":0,
            "peak_server_rss_bytes":0,"peak_store_bytes":0,"maximum_cycle_gap_seconds":0,"sample_sequence":0,"last_samples":[]}
    if "source_provenance" in cfg:report["source_provenance"]=cfg["source_provenance"]
    sync_json(root/"report.json",report)
    proc=None;states=[0]*8;titles=[""]*8;lat=[];started=None;last_clock=None;epoch=None;epoch_requests=0
    def start():
        nonlocal proc,epoch,epoch_requests
        unchanged()
        log=root/"server-current.log"
        out=log.open("w");proc=subprocess.Popen([binary],env=env,stdin=subprocess.DEVNULL,stdout=out,stderr=out);out.close()
        deadline=time.monotonic()+10
        while time.monotonic()<deadline and proc.poll() is None:
            if "listening" in log.read_text():epoch=time.monotonic();epoch_requests=report["requests"];return
            time.sleep(.03)
        raise RuntimeError("server startup failed: "+log.read_text()[-800:])
    def stop():
        nonlocal proc
        require(proc is not None and proc.poll() is None,"server stopped unexpectedly")
        proc.terminate()
        try:proc.wait(timeout=10)
        except subprocess.TimeoutExpired:proc.kill();proc.wait();raise RuntimeError("graceful shutdown timeout")
        require(proc.returncode==0,f"server exit {proc.returncode}")
        proc=None
    def ask(path,want,body=None):
        t=time.perf_counter();c=http.client.HTTPConnection("127.0.0.1",cfg["port"],timeout=5)
        try:
            data=None if body is None else json.dumps(body,ensure_ascii=False).encode()
            c.request("GET" if data is None else "POST",path,data,{} if data is None else {"Content-Type":"application/json","Origin":origin})
            response=c.getresponse();raw=response.read()
            require(response.status==200 and json.loads(raw)==want,(path,response.status,raw[:200],want))
            return (time.perf_counter()-t)*1000
        finally:c.close()
    def request(path,want,body=None):
        lat.append(ask(path,want,body));report["requests"]+=1
    def summary():
        request("/summary/0",{"total":sum(x>0 for x in states),"pending":states.count(1),"completed":states.count(2),"states":states})
    def verify():
        summary()
        for i in range(8):
            request(f"/todo/{i+1}",titles[i]);request(f"/state/{i+1}",states[i])
    def snapshot():
        data=(store/"todos.terndb").read_bytes()
        require(data[:8]==b"TERNDB1\0" and hashlib.sha256(data[40:]).digest()==data[8:40],"invalid snapshot wrapper")
        raw=root/"inspect.sqlite";raw.write_bytes(data[40:])
        with sqlite3.connect(f"file:{raw}?mode=ro",uri=True) as db:
            require(db.execute("pragma integrity_check").fetchone()==("ok",),"SQLite integrity failure")
            actual=db.execute("select id,title,done from todos order by id").fetchall()
            require(actual==[(i+1,titles[i],states[i]-1) for i in range(8) if states[i]],actual)
        raw.unlink()
        return hashlib.sha256(data).hexdigest()
    def continuity():
        nonlocal last_clock
        current=clock_sample()
        if last_clock is not None:
            gap=current[0]-last_clock[0]
            report["maximum_cycle_gap_seconds"]=max(report["maximum_cycle_gap_seconds"],round(gap,6))
            require(gap<=cfg["max_continuity_gap_seconds"],f"unexpected harness gap {gap:.3f}s")
        if started is not None:
            t=current[0]-started[0];boot=current[1]-started[1];wall=current[2]-started[2]
            require(abs(boot-t)<=cfg["max_suspend_delta_seconds"],"host suspend/clock continuity failure")
            require(abs(wall-t)<=cfg["max_clock_drift_seconds"],"wall clock continuity failure")
            require(pathlib.Path("/proc/sys/kernel/random/boot_id").read_text().strip()==report["boot_id"],"boot ID changed")
        last_clock=current
        return current
    def sample():
        now=continuity();unchanged()
        ordered=sorted(lat)
        q=lambda x:round(ordered[int((len(ordered)-1)*x)],4) if ordered else None
        report["sample_sequence"]+=1
        entry={"run_id":cfg["run_id"],"sequence":report["sample_sequence"],"boot_id":report["boot_id"],
               "monotonic_seconds":now[0],"boottime_seconds":now[1],"elapsed_seconds":round(now[0]-started[0],3),"heartbeat_utc":utc(now[2]),"requests":report["requests"],"sample_requests":len(ordered),
               "p50_ms":q(.5),"p95_ms":q(.95),"p99_ms":q(.99),"peak_server_rss_bytes":report["peak_server_rss_bytes"],"peak_store_bytes":report["peak_store_bytes"],"restarts":report["successful_restarts"]}
        append_json(root/"samples.jsonl",entry)
        report["last_samples"]=(report["last_samples"]+[entry])[-10:]
        report["heartbeat_utc"]=entry["heartbeat_utc"];report["elapsed_seconds"]=entry["elapsed_seconds"]
        report["expected_states"]=states[:];report["expected_titles"]=titles[:]
        lat.clear();sync_json(root/"report.json",report)
    def interrupt(_sig,_frame):raise InterruptedError("harness signal interruption")
    signal.signal(signal.SIGTERM,interrupt)
    signal.signal(signal.SIGINT,interrupt)
    try:
        start();verify()
        started=clock_sample();last_clock=started
        report.update(status="running",started_utc=utc(started[2]),expected_end_utc=utc(started[2]+cfg["duration_seconds"]),started_monotonic_seconds=started[0],started_boottime_seconds=started[1],heartbeat_utc=utc(started[2]),elapsed_seconds=0)
        sync_json(root/"report.json",report)
        last_sample=started[0]
        with concurrent.futures.ThreadPoolExecutor(max_workers=cfg["clients"]) as pool:
            while time.monotonic()-started[0]<cfg["duration_seconds"]:
                continuity()
                cyc=report["cycles"];i=cyc%8;slot=i+1
                title=f"frozen-{cyc} 🌊 <literal>"
                request(f"/todo/{slot}",title,{"text":title});titles[i]=title
                if states[i]==0:states[i]=1
                action=2 if states[i]==2 else 1;states[i]=1 if action==2 else 2
                request(f"/state/{slot}",states[i],{"action":action})
                if cyc%5==4:
                    request(f"/state/{slot}",0,{"action":3});states[i]=0;titles[i]=""
                items=[(f"/todo/{j%8+1}",titles[j%8]) if j%2==0 else (f"/state/{j%8+1}",states[j%8]) for j in range(cfg["burst"])]
                values=list(pool.map(lambda pair:ask(*pair),items));lat.extend(values);report["requests"]+=len(values)
                summary();report["cycles"]+=1
                require(proc.poll() is None,"unexpected app exit")
                report["peak_server_rss_bytes"]=max(report["peak_server_rss_bytes"],process_rss(proc.pid))
                report["peak_store_bytes"]=max(report["peak_store_bytes"],sum(f.stat().st_size for f in store.iterdir() if f.is_file()))
                require(report["peak_server_rss_bytes"]<=cfg["max_server_rss_bytes"],"RSS bound exceeded")
                require(report["peak_store_bytes"]<=cfg["max_store_bytes"],"database bound exceeded")
                if time.monotonic()-epoch>=cfg["restart_seconds"] or report["requests"]-epoch_requests>=cfg["restart_connection_budget"]:
                    stop();digest=snapshot();start();verify();report["successful_restarts"]+=1
                    append_json(root/"restarts.jsonl",{"utc":utc(),"requests":report["requests"],"snapshot_sha256":digest,"reason":"controlled restart"})
                    report["last_snapshot_sha256"]=digest
                if time.monotonic()-last_sample>=cfg["sample_seconds"]:
                    sample();last_sample=time.monotonic()
                time.sleep(min(cfg["cycle_interval_seconds"],max(0,started[0]+cfg["duration_seconds"]-time.monotonic())))
        continuity();stop();report["final_snapshot_sha256"]=snapshot();start();verify();stop();require(snapshot()==report["final_snapshot_sha256"],"final read changed database")
        report["successful_restarts"]+=1;report["exact_final_snapshot"]=True
        sample();require(report["elapsed_seconds"]>=cfg["duration_seconds"],"duration incomplete")
        if stress:require(report["requests"]>=cfg["minimum_requests"],"minimum stress requests not reached")
        report["status"]="pass";report["finished_utc"]=utc();sync_json(root/"report.json",report)
    except BaseException as exc:
        report["errors"]+=1;report["status"]="interrupted" if isinstance(exc,InterruptedError) else "fail"
        report["failure"]=str(exc)[:1000];report["finished_utc"]=utc()
        if started is not None:report["elapsed_seconds"]=round(time.monotonic()-started[0],3)
        sync_json(root/"report.json",report)
        raise
    finally:
        if proc is not None and proc.poll() is None:proc.kill();proc.wait()
    print(json.dumps({k:report[k] for k in ("run_id","mode","status","elapsed_seconds","requests","errors","successful_restarts","peak_server_rss_bytes","peak_store_bytes","exact_final_snapshot")},indent=2))

def main():
    p=argparse.ArgumentParser(description=__doc__);s=p.add_subparsers(dest="action",required=True)
    a=s.add_parser("prepare")
    a.add_argument("--source-root",type=pathlib.Path,required=True)
    a.add_argument("--cli",type=pathlib.Path,required=True)
    a.add_argument("--runtime-archive",type=pathlib.Path,required=True)
    a.add_argument("--root",type=pathlib.Path,required=True)
    a.add_argument("--candidate",required=True)
    mode=a.add_mutually_exclusive_group()
    mode.add_argument("--rehearsal-seconds",type=int)
    mode.add_argument("--stress-hour",action="store_true",help="fixed 3600-second high-load test, not official 72-hour soak")
    a.add_argument("--source-archive",type=pathlib.Path,help="verified source ZIP for stress-hour only")
    a.add_argument("--source-tree",help="independently verified Git tree SHA1 for stress-hour snapshot")
    a.add_argument("--source-archive-sha256",help="trusted exact source ZIP SHA256 for stress-hour snapshot")
    mode.add_argument("--stress-rehearsal-seconds",type=int,help="10..600 second high-load rehearsal, never a pass for stress-hour")
    a.set_defaults(fn=prepare)
    b=s.add_parser("run");b.add_argument("--root",type=pathlib.Path,required=True);b.set_defaults(fn=run)
    args=p.parse_args();args.fn(args)
if __name__=="__main__":main()
