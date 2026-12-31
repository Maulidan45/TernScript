#!/usr/bin/env python3
"""Ensure failed builds clean only their own private TMPDIR directories."""
import os,pathlib,subprocess,tempfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
checks=0
def check(ok,detail=""):
    global checks
    assert ok,detail
    checks+=1
with tempfile.TemporaryDirectory(prefix="tern-build-hygiene.") as d:
    parent=pathlib.Path(d)
    work=parent/"project";work.mkdir()
    temp=parent/"tmp";temp.mkdir(mode=0o700)
    sentinel=temp/"unrelated";sentinel.mkdir();(sentinel/"untouched").write_bytes(b"keep")
    marker=temp/"marker";marker.write_bytes(b"keep")
    env=os.environ|{"TMPDIR":str(temp)}
    source=work/"main.tern";source.write_text('print("Hello")\n')
    def call(*args,ok=True,extra=None):
        r=subprocess.run([CLI,*args],cwd=work,env=env|(extra or {}),text=True,capture_output=True,timeout=30)
        check((r.returncode==0)==ok,(args,r.stdout,r.stderr,r.returncode))
        check(set(p.name for p in temp.iterdir())=={"unrelated","marker"},list(temp.iterdir()))
        check(marker.read_bytes()==b"keep" and (sentinel/"untouched").read_bytes()==b"keep")
        return r
    call("build","--managed")
    managed=work/".tern-build";unknown=managed/"unknown"
    unknown.write_bytes(b"unregistered")
    before={p.name:p.read_bytes() for p in managed.iterdir()}
    for _ in range(4):
        call("build","--managed",ok=False)
        check({p.name:p.read_bytes() for p in managed.iterdir()}==before)
    unknown.unlink()
    call("clean")
    call("build","--target","wasm","--profile","size","-o","app.wasm")
    call("build","--target","wasm","-o","bad.wasm",ok=False,extra={"TERN_WASM_LD":str(parent/"nonexistent-linker")})
    source.write_text("use std.db\nprint(db.query(\"SELECT 1\"))\n")
    (work/"ternscript.toml").write_text("[permissions]\ndatabase_memory=true\n")
    call("build","-o","no-runtime",ok=False,extra={"TERN_DB_LIB":str(parent/"nonexistent.a")})
    source.write_text('print("x")\nassert(false)\n')
    r=call("run",ok=False);check(r.returncode==73 and "TERN-R0003" in r.stderr,r)
    call("test","main.tern",ok=False)
    source.write_text('let invalid:Int="not integer"\n')
    call("build",ok=False)
print(f"PASS {checks} actual private TMPDIR cleanup and untouched-file checks")
