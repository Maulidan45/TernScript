#!/usr/bin/env python3
"""Actual local init/package/doc/audit/bench CLI and failure checks."""
import hashlib
import json
import math
import os
import pathlib
import subprocess
import tempfile
import time

ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
base={k:v for k,v in os.environ.items() if not k.startswith("TERN_")}
checks=0
def check(ok,detail=None):
    global checks
    assert ok,detail
    checks+=1
with tempfile.TemporaryDirectory() as tmp:
    root=pathlib.Path(tmp)
    def call(*args,cwd=root,ok=True,timeout=30,env=base):
        r=subprocess.run([CLI,*args],cwd=cwd,input=b"",capture_output=True,text=False,env=env,timeout=timeout)
        check((r.returncode==0)==ok,(args,r.returncode,r.stdout,r.stderr))
        return r
    project=root/"example";project.mkdir()
    call("init",str(project))
    source=project/"main.tern";manifest=project/"ternscript.toml"
    originals=(source.read_bytes(),manifest.read_bytes())
    check("example" in manifest.read_text() and b"Hello" in source.read_bytes())
    check(call("run",cwd=project).stdout==b"Hello, TernScript!\n")
    call("init",cwd=project,ok=False);check((source.read_bytes(),manifest.read_bytes())==originals)
    partial=root/"partial";partial.mkdir();(partial/"main.tern").write_text("keep me")
    call("init",str(partial),ok=False);check((partial/"main.tern").read_text()=="keep me" and not (partial/"ternscript.toml").exists())
    target=root/"targetdir";target.mkdir();link=root/"link";link.symlink_to(target,target_is_directory=True)
    call("init",str(link),ok=False);check(list(target.iterdir())==[])
    outside=root/"outside";outside.write_text("untouched")
    bad=root/"bad";bad.mkdir();(bad/"ternscript.toml").symlink_to(outside)
    call("init",str(bad),ok=False);check(outside.read_text()=="untouched" and not (bad/"main.tern").exists())
    call("init",str(root/"absent"),ok=False)
    call("new","fresh");check((root/"fresh/main.tern").is_file() and (root/"fresh/ternscript.toml").is_file())
    call("new","fresh",ok=False)
    call("init","extra","args",ok=False)
    default=root/"default";default.mkdir();call("init",cwd=default);check((default/"main.tern").exists())
    # Source metadata only, no application evaluation or string literal leakage.
    source.write_text('''use std.text
struct Pair { number:Int, flags:Array<Bool,2> }
pub fn add(a:Int,b:Int)->Int=a+b
fn make()->Pair=Pair(number:7,flags:[true,false])
fn sensitive()->Text=text.new("DO_NOT_PRINT_SECRET")
fn answer(a:Pair)->Int=a.number
assert(false)
''')
    r=call("doc",cwd=project)
    md=r.stdout.decode()
    check("# TernScript project documentation" in md and "struct Pair" in md and "Array<Bool,2>" in md)
    check("pub fn add(a: Int, b: Int) -> Int" in md and "fn answer(a: Pair) -> Int" in md and "memory.text" in md)
    check("DO_NOT_PRINT_SECRET" not in md)
    check(not (project/"main").exists())
    report=json.loads(call("doc","--format","json",cwd=project).stdout)
    check(report["kind"]=="documentation" and report["project"]["name"]=="example" and report["target"]=="native-linux-x86_64")
    check({x["name"] for x in report["functions"]}=={"add","make","sensitive","answer"})
    check(any(x["return"]=="Pair" for x in report["functions"]))
    check(report["records"][0]["fields"][1]["type"]=="Array<Bool,2>")
    check("DO_NOT_PRINT_SECRET" not in json.dumps(report))
    check(call("audit",cwd=project).stdout.startswith(b"Local integrity audit: PASS"))
    audit=json.loads(call("audit","--format","json",cwd=project).stdout)
    check(audit["status"]=="pass" and audit["manifest"]=="validated" and audit["dependency_lock"]=="not_required" and audit["verified_dependency_count"]==0)
    check(not any(audit[x] for x in ["application_executed","network_used","vulnerability_scan","independent_security_audit","production_certification"]))
    check("memory.text" in audit["required_effects"])
    check(not (project/"main").exists())
    call("doc","-o","out",cwd=project,ok=False)
    call("audit","-o","out",cwd=project,ok=False);check(not (project/"out").exists())
    manifest.unlink()
    audit=json.loads(call("audit","--format","json",cwd=project).stdout)
    check(audit["manifest"]=="absent_default_denial")
    manifest.write_bytes(originals[1])
    # Actual typed contract metadata and frontend capability verification;
    # no server or browser required for documentation/integrity audit.
    summary=json.loads(call("doc",str(ROOT/"examples/todo/server.tern"),"--format","json").stdout)
    check(len(summary["contracts"]["endpoints"])==5 and "network.listen" in summary["effects"]["required"])
    ui=json.loads(call("audit",str(ROOT/"examples/todo/ui/main.tern"),"--target","wasm","--format","json").stdout)
    check(ui["target"]=="wasm" and "network.contract" in ui["required_effects"] and "ui.dom" in ui["required_effects"])
    # Missing manifest grant fails audit with actual compiler diagnostic.
    source.write_text('use std.http\nprint(http.serve(8118,"x",1))')
    r=call("audit","--format","json",cwd=project,ok=False);check(b"TERN-E0403" in r.stdout)
    # Local package aliases are exact existing operations; changed source fails
    # integrity audit until explicit local relock. No remote dependency fetch.
    pkg=project/"packages"/"calc";pkg.mkdir(parents=True)
    (pkg/"ternscript.toml").write_text('[project]\nname="calc"\nversion="1.0.0"\n')
    (pkg/"main.tern").write_text("pub fn triple(x:Int)->Int=x*3\n")
    source.write_text("use calc\nprint(calc.triple(7))")
    call("add","packages/calc",cwd=project)
    lock=project/"ternscript.lock";before=lock.read_bytes()
    audit=json.loads(call("audit","--format","json",cwd=project).stdout)
    check(audit["verified_dependency_count"]==1 and audit["dependency_lock"]=="verified" and audit["dependencies"]==[{"name":"calc","version":"1.0.0"}])
    check(lock.read_bytes()==before)
    (pkg/"main.tern").write_text("pub fn triple(x:Int)->Int=x*4\n")
    r=call("audit","--format","json",cwd=project,ok=False);check(b"TERN-E0404" in r.stdout and lock.read_bytes()==before)
    call("update",cwd=project)
    check(lock.read_bytes()!=before)
    check(call("run",cwd=project).stdout==b"28\n")
    before=lock.read_bytes()
    # Duplicate lock keys, even identical values, are ambiguous and denied.
    obj=json.loads(before);duplicate=b'{"format":1,"format":1,"packages":'+json.dumps(obj["packages"]).encode()+b'}'
    lock.write_bytes(duplicate)
    r=call("audit","--format","json",cwd=project,ok=False);check(b"TERN-E0404" in r.stdout and lock.read_bytes()==duplicate)
    call("update",cwd=project);check(lock.read_bytes()==before)
    badlock=json.loads(before);badlock["packages"][0]["source_sha256"]="0"*64;lock.write_text(json.dumps(badlock))
    r=call("audit","--format","json",cwd=project,ok=False);check(b"TERN-E0404" in r.stdout)
    call("update",cwd=project)
    call("update","remote",cwd=project,ok=False)
    call("remove","calc",cwd=project);check((pkg/"main.tern").is_file() and not json.loads(lock.read_text())["packages"])
    # Empty lock also strict; archive duplicate keys denied before install writes.
    lock.write_text('{"format":1,"format":1,"packages":[]}')
    source.write_text('print("pure")')
    r=call("audit","--format","json",cwd=project,ok=False);check(b"TERN-E0404" in r.stdout)
    call("update",cwd=project)
    call("pkg","pack",cwd=pkg)
    archive=pkg/"calc-1.0.0.ternpkg"
    original=archive.read_bytes()
    obj=json.loads(original)
    duplicate=b'{"name":"calc",'+original.lstrip()[1:]
    dup=root/"dup.ternpkg";dup.write_bytes(duplicate)
    r=call("pkg","install",str(dup),cwd=project,ok=False);check(b"invalid package archive" in r.stderr)
    check(not json.loads(lock.read_text())["packages"])
    # Bench compiles real native code once, bounded samples, no app stdout or env.
    source.write_text('''fn sum(n:Int)->Int {
      var t=0
      for i in 0..n {t+=i}
      return t
    }
    assert(sum(100)==4950)
    print("application print suppressed")
    ''')
    names=sorted(x.name for x in project.iterdir())
    r=call("bench","--runs","5","--warmups","2","--format","json",cwd=project)
    bench=json.loads(r.stdout)
    check(bench["kind"]=="native_process_benchmark" and bench["runs"]==5 and bench["warmups"]==2 and len(bench["samples_ms"])==5)
    samples=bench["samples_ms"]
    check(samples==sorted(samples) and all(math.isfinite(x) and x>=0 for x in samples))
    check(bench["min_ms"]==samples[0] and bench["max_ms"]==samples[-1] and bench["p50_ms"]==samples[2] and bench["p95_ms"]==samples[3])
    check(abs(bench["mean_ms"]-sum(samples)/len(samples))<1e-9 and bench["codegen_link_ms"]>0 and bench["executable_bytes"]>0)
    check(sorted(x.name for x in project.iterdir())==names)
    check("application print suppressed" not in r.stdout.decode())
    check(call("bench","--runs","1","--warmups","0",cwd=project).stdout.startswith(b"Native benchmark: 1 runs"))
    # Pure memory/Text/JSON computation is benchmarkable.
    source.write_text('use std.json\nuse std.text\nlet t=text.new("123")\nassert(json.get_int(t,"")==123)')
    r=call("bench","--runs","1","--warmups","0","--format","json",cwd=project)
    check(json.loads(r.stdout)["runs"]==1)
    for count in ["0","01","101","-1","+1","x","99999999999999"]:
        call("bench","--runs",count,cwd=project,ok=False)
    for count in ["00","11","-1"]:
        call("bench","--warmups",count,cwd=project,ok=False)
    call("bench","--runs",cwd=project,ok=False)
    call("bench","--target","wasm",cwd=project,ok=False)
    call("bench","-o","out",cwd=project,ok=False);check(not (project/"out").exists())
    call("check","--runs","2",cwd=project,ok=False)
    source.write_text("assert(false)")
    r=call("bench","--runs","1","--warmups","0","--format","json",cwd=project,ok=False)
    check(b"benchmark child failed" in r.stderr and not r.stdout)
    # Real timeout of a live native application, no unbounded process.
    source.write_text('while true {print("spin")}')
    start=time.monotonic()
    r=call("bench","--runs","1","--warmups","0",cwd=project,ok=False,timeout=20)
    elapsed=time.monotonic()-start
    check(b"benchmark child timed out" in r.stderr and 9.5<=elapsed<19,(elapsed,r.stderr))
    for code,permission in [
        ('use std.http\nprint(http.serve(8118,"x",1))','network_listen=["127.0.0.1:8118"]'),
        ('use std.db\nprint(db.query("SELECT 1"))','database_memory=true'),
        ('use std.io\nprint(io.arg_count())','process_args=true'),
        ('use std.io\nlet t=io.read_stdin()','stdin_read=true'),
        ('use std.fs\nlet t=fs.read_text("input.txt")','filesystem_read=["input.txt"]'),
        ('use std.task\nasync fn a(){await task.sleep(1)}\nprint(task.run(a))','task_schedule=true'),
    ]:
        source.write_text(code);manifest.write_text("[permissions]\n"+permission+"\n")
        r=call("bench","--format","json",cwd=project,ok=False)
        check(b"TERN-E0403" in r.stdout and b"bench requires native computation" in r.stdout,(code,r.stdout,r.stderr))
print(f"PASS {checks} actual init/package/doc/integrity audit/native benchmark checks")
