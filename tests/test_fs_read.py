#!/usr/bin/env python3
"""Actual bounded native file input and transitive compile-time permissions."""
import hashlib
import json
import os
import pathlib
import subprocess
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[1]
CLI = pathlib.Path(os.environ.get("TERN_TEST_CLI", ROOT/"target/release/ternscript")).resolve()
checks=0
def check(ok,detail=None):
    global checks
    assert ok,detail
    checks+=1

base={k:v for k,v in os.environ.items() if not k.startswith("TERN_")}
with tempfile.TemporaryDirectory() as tmp:
    root=pathlib.Path(tmp)
    src=root/"main.tern";manifest=root/"ternscript.toml";app=root/"app"
    data=root/"data";data.mkdir(mode=0o700)
    f=data/"input.txt"
    grant='[permissions]\nfilesystem_read=["input.txt"]\n'
    code='use std.fs\nuse std.text\nfn load()->Int {\n let t=fs.read_text("input.txt")\n print(text.chars(t))\n return text.bytes(t)\n}\nprint(load())\nassert(text.live()==0)\n'
    src.write_text(code);manifest.write_text(grant)
    def call(*args,env=base):
        return subprocess.run([CLI,*args],cwd=root,env=env,capture_output=True,text=True,timeout=20)
    def compile_bad(source,permissions,error,extra=()):
        src.write_text(source);manifest.write_text(permissions)
        r=call("check","--format","json",*extra)
        check(r.returncode!=0 and error in r.stdout+r.stderr,(source,r.stdout,r.stderr))
    for name in ["", ".", "..", "../input.txt", "sub/input.txt", "/input.txt", "x\\\\y", ".hidden", "猫.txt", "a b", "a,b", "a"*65]:
        compile_bad('use std.fs\nlet t=fs.read_text('+json.dumps(name,ensure_ascii=False)+')\n',grant,"TERN-E0403")
    compile_bad('use std.fs\nlet n="input.txt"\nlet t=fs.read_text(n)',grant,"TERN-E0403")
    compile_bad('use std.fs\nlet t=fs.read_text()',grant,"TERN-E0403")
    compile_bad('use std.fs\nlet t=fs.read_text("input.txt","other")',grant,"TERN-E0403")
    for perms in ["", "[permissions]\nfilesystem_read=[]", '[permissions]\nfilesystem_read=["other.txt"]', '[permissions]\nfilesystem_read=["/"]','[permissions]\nfilesystem_read=["input.txt","input.txt"]','[permissions]\nfilesystem_read=true','[permissions]\nfilesystem_read='+json.dumps([f"a{i}" for i in range(17)])]:
        compile_bad(code,perms,"TERN-E0403")
    compile_bad(code,grant,"TERN-E0402",("--target","wasm"))
    compile_bad('use std.fs\nuse std.task\nfn get(){let t=fs.read_text("input.txt")}\nasync fn a(){get()}\nprint(task.run(a))',grant+'task_schedule=true\n',"TERN-E0220")
    compile_bad('use std.fs\nuse std.db\nfn helper()->Int {let t=fs.read_text("input.txt")\n return 0}\nfn tx()->Int=helper()\nassert(db.open_store("notes")==0)\nprint(db.transaction(tx))',grant+'database_store="notes"\n',"TERN-E0241")
    common='use std.fs\nuse std.http\nfn helper()->Int {let t=fs.read_text("input.txt")\n return 0}\n'
    for handler,serve in [
        ('fn h(id:Int)->Int=helper()', 'http.serve_routes(8094,1,"GET","/x",h)'),
        ('fn h(id:Int)->Int=helper()', 'http.serve_json(8094,"/x",h,1)'),
        ('fn h()->String {let n=helper()\nreturn "x"}','http.serve_route(8094,"/x",h,1)'),
    ]:
        compile_bad(common+handler+'\nprint('+serve+')',grant+'network_listen=["127.0.0.1:8094"]\n',"TERN-E0403")
    compile_bad('use std.fs\nlet t=fs.read_text("input.txt")\nlet u=t',grant,"TERN-E0212")
    src.write_text(code);manifest.write_text(grant)
    r=call("context");check(r.returncode==0,r.stderr)
    ctx=json.loads(r.stdout)
    check(ctx["effects"]["read_files"]==["input.txt"] and "filesystem.read" in ctx["effects"]["required"])
    check(any(x["op"]=="fs.read_text" for x in ctx["text_ir"]))
    for profile in ["debug","release","size"]:
        r=call("build","--profile",profile,"-o",str(app));check(r.returncode==0,r.stderr)
    env={**base,"TERN_ALLOW_FS_READ":"input.txt","TERN_FS_READ_DIR":str(data)}
    def execute(e=env):
        return subprocess.run([app],env=e,capture_output=True,text=True,timeout=3)
    def write(raw):
        f.write_bytes(raw);f.chmod(0o600)
    def denied(e=env):
        r=execute(e)
        check(r.returncode==77 and r.stderr.strip()=="TERN-R0503: file input denied or invalid" and r.stdout=="",(r.returncode,r.stdout,r.stderr))
    for raw,chars in [("Halo 🌊\n".encode(),7),(b"",0),(b"x"*65536,65536),(("é"*32768).encode(),32768)]:
        write(raw);sha=hashlib.sha256(raw).digest();r=execute()
        check(r.returncode==0 and r.stdout==f"{chars}\n{len(raw)}\n",(len(raw),r.stdout,r.stderr))
        check(hashlib.sha256(f.read_bytes()).digest()==sha)
    for raw in [b"x"*65537,b"secret\x00tail",b"\xff",b"\xed\xa0\x80"]:
        write(raw);denied()
    write(b"valid")
    denied({**base,"TERN_FS_READ_DIR":str(data)})
    denied({**base,"TERN_ALLOW_FS_READ":"input.txt"})
    for allow in ["","other.txt","Input.txt","input.txt,input.txt","input.txt,"," input.txt","input.txt,../x","input.txt,"+",".join(f"x{i}" for i in range(16))]:
        denied({**env,"TERN_ALLOW_FS_READ":allow})
    r=execute({**env,"TERN_ALLOW_FS_READ":"other.txt,input.txt"})
    check(r.returncode==0 and r.stdout=="5\n5\n")
    for p in [".",str(data)+"/",str(data)+"/../data",str(root/"missing")]:
        denied({**env,"TERN_FS_READ_DIR":p})
    data.chmod(0o755);denied();data.chmod(0o700)
    f.chmod(0o644);denied();f.chmod(0o600)
    f.chmod(0o400);denied();f.chmod(0o600)
    # File link and directory path denial, including intermediate aliases.
    alias=root/"alias";alias.symlink_to(data,target_is_directory=True)
    denied({**env,"TERN_FS_READ_DIR":str(alias)})
    intermediate=root/"middle";intermediate.mkdir(mode=0o700)
    nested=intermediate/"nested";nested.symlink_to(data,target_is_directory=True)
    denied({**env,"TERN_FS_READ_DIR":str(nested)})
    original=data/"original";f.rename(original)
    f.symlink_to(original);denied();f.unlink()
    os.link(original,f);denied();f.unlink()
    os.mkfifo(f,0o600);denied();f.unlink()
    f.mkdir(mode=0o700);denied();f.rmdir()
    denied()
    original.rename(f);check(execute().stdout=="5\n5\n")
    # Repeated reads clean up each owner rather than retaining file handles.
    src.write_text('use std.fs\nuse std.text\nfor i in 0..1200 {\n let t=fs.read_text("input.txt")\n assert(text.live()==1)\n}\nassert(text.live()==0)\nprint("ok")')
    r=call("build","-o",str(app));check(r.returncode==0,r.stderr)
    r=execute();check(r.returncode==0 and r.stdout=="ok\n",r.stderr)
    # Real shipped example, not a Python implementation.
    raw="Halo TernScript 🌊\n"
    write(raw.encode())
    r=call("run",str(ROOT/"examples/file_processing/main.tern"),env=env)
    check(r.returncode==0 and r.stdout==f"{len(raw.encode())}\n{len(raw)}\ntrue\nHalo TernScript 0.1 🌊\n\n",(r.stdout,r.stderr))
    write(b"valid")
    # Multiple actual reads, independent fresh Text, exact allowlist.
    (data/"other.txt").write_text("世界");(data/"other.txt").chmod(0o600)
    src.write_text('use std.fs\nuse std.text\nfn f(){\n let a=fs.read_text("input.txt")\n let b=fs.read_text("other.txt")\n assert(text.live()==2)\n text.print(a)\n text.print(b)\n}\nf()\nassert(text.live()==0)')
    manifest.write_text('[permissions]\nfilesystem_read=["input.txt","other.txt"]')
    r=call("build","-o",str(app));check(r.returncode==0,r.stderr)
    r=execute({**env,"TERN_ALLOW_FS_READ":"input.txt,other.txt"});check(r.returncode==0 and r.stdout=="valid\n世界\n",r.stderr)
    r=execute();check(r.returncode==77 and r.stdout=="" and r.stderr.strip()=="TERN-R0503: file input denied or invalid")
    # Actual file input plus separate native DB runtime in one executable.
    src.write_text('use std.fs\nuse std.text\nuse std.db\nlet t=fs.read_text("input.txt")\nassert(db.exec("CREATE TABLE items(value TEXT)")==0)\nassert(db.bind_text_owned("INSERT INTO items VALUES(?1)",t)==1)\nlet u=db.query_text("SELECT value FROM items")\ntext.print(u)')
    manifest.write_text(grant+'database_memory=true\n')
    r=call("build","-o",str(app));check(r.returncode==0,r.stderr)
    r=execute({**env,"TERN_ALLOW_DB":"memory"});check(r.returncode==0 and r.stdout=="valid\n",(r.stdout,r.stderr))
    # Package cannot declare its own file authority; after removing it,
    # consumers still need explicit root grant and runtime allowlist.
    pkg=root/"pkg";pkg.mkdir()
    (pkg/"main.tern").write_text('use std.fs\npub fn load()->Text=fs.read_text("input.txt")')
    (pkg/"ternscript.toml").write_text('[project]\nname="reader"\nversion="1.0.0"\n'+grant)
    manifest.write_text('[project]\nname="app"\nversion="1.0.0"\n')
    src.write_text('use reader\nuse std.text\nlet t=reader.load()\ntext.print(t)')
    r=call("pkg","add","pkg");check(r.returncode!=0,r.stdout)
    r=subprocess.run([CLI,"pkg","pack"],cwd=pkg,capture_output=True,text=True,timeout=10);check(r.returncode!=0)
    (pkg/"ternscript.toml").write_text('[project]\nname="reader"\nversion="1.0.0"\n')
    r=call("pkg","add","pkg");check(r.returncode==0,r.stderr)
    r=call("check","--format","json");check(r.returncode!=0 and "TERN-E0403" in r.stdout)
    with manifest.open("a") as out:out.write(grant)
    r=call("run",env=env);check(r.returncode==0 and r.stdout=="valid\n",(r.stdout,r.stderr))
print(f"PASS {checks} bounded native file-input, optional link, permission, owner cleanup and package checks")
