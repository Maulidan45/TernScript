#!/usr/bin/env python3
"""Real Node CLI termination regression; no engine flags, no skipped traps."""
import argparse,hashlib,os,pathlib,subprocess,tempfile,time,json
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI", ROOT/"target/release/ternscript")).resolve()
RUN=ROOT/"targets/wasm/run.mjs"
p=argparse.ArgumentParser()
p.add_argument("--repeats",type=int,default=100)
p.add_argument("--report",type=pathlib.Path)
a=p.parse_args()
assert 1<=a.repeats<=1000
def execute(cmd,timeout=15):
    t=time.monotonic();r=subprocess.run(list(map(str,cmd)),capture_output=True,text=True,timeout=timeout)
    return r,time.monotonic()-t
def build(folder,name,src):
    f=folder/(name+".tern");w=folder/(name+".wasm")
    f.write_text(src)
    r,_=execute([CLI,"build",f,"--target","wasm","-o",w])
    assert r.returncode==0,(r.stdout,r.stderr)
    return w
def error_case(path,expected,stdout=""):
    r,t=execute(["node",RUN,path] if path else ["node",RUN])
    assert r.returncode==1 and r.stdout==stdout and expected in r.stderr,(r.returncode,r.stdout,r.stderr)
    return t
with tempfile.TemporaryDirectory(prefix="tern-node-runner-") as temp:
    d=pathlib.Path(temp)
    hello=build(d,"hello","print(42)\n")
    r,t=execute(["node",RUN,hello]);assert r.returncode==0 and r.stdout=="42\n" and not r.stderr,(r.stdout,r.stderr)
    print("success: exact stdout and status",round(t,3),flush=True)
    trap=build(d,"trap","print(7)\nassert(false)\n")
    error_case(trap,"TERN-R","7\n")
    error_case(None,"Usage: node run.mjs app.wasm")
    error_case(d/"missing.wasm","ENOENT")
    invalid=d/"bad.wasm";invalid.write_bytes(b"not wasm")
    error_case(invalid,"Error")
    # Forge an unapproved import in an otherwise real compiled module.
    forged=d/"forged.wasm";b=hello.read_bytes()
    assert b.count(b"tern_print_i64")==1
    forged.write_bytes(b.replace(b"tern_print_i64",b"evil_print_i64"))
    error_case(forged,"import")
    stress="use std.collections\nvar v=collections.list()\nfor i in 0..131072 {collections.push(v,i)}\n"+"\n".join(f"let full{i}=collections.clone(v)" for i in range(63))+"\nprint(collections.pop(v))\nvar extra=collections.list()\ncollections.push(extra,1)"
    wasm=build(d,"main",stress)
    sha=hashlib.sha256(wasm.read_bytes()).hexdigest()
    times=[]
    for i in range(a.repeats):
        t=error_case(wasm,"TERN-R0502: List capacity budget exceeded","131071\n")
        times.append(t)
        if (i+1)%10==0: print(f"{i+1}/{a.repeats} exact stress traps terminated normally",flush=True)
    result={"node":execute(["node","--version"])[0].stdout.strip(),"stress_sha256":sha,"attempts":len(times),"correct_exit_and_output":len(times),"max_seconds":round(max(times),4),"mean_seconds":round(sum(times)/len(times),4),"default_engine":True,"other_cases":6}
    if a.report:a.report.write_text(json.dumps(result,indent=2)+"\n")
    print(json.dumps(result),flush=True)
    print(f"PASS {a.repeats} default-Node stress executions and 6 CLI outcome checks",flush=True)
