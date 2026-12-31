#!/usr/bin/env python3
"""Native CLI argv and stdin validation, affine owners and explicit grants."""
import json
import os
import pathlib
import subprocess
import tempfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
checks=0
def check(ok,detail=None):
    global checks
    assert ok,detail
    checks+=1
base={k:v for k,v in os.environ.items() if not k.startswith("TERN_")}
ARGS={**base,"TERN_ALLOW_ARGS":"1"}
STDIN={**base,"TERN_ALLOW_STDIN":"1"}
BOTH={**ARGS,"TERN_ALLOW_STDIN":"1"}
grant='[permissions]\nprocess_args=true\nstdin_read=true\n'
with tempfile.TemporaryDirectory() as tmp:
    root=pathlib.Path(tmp);src=root/"main.tern";manifest=root/"ternscript.toml";app=root/"app"
    def call(*args,env=base,data=b""):
        return subprocess.run([CLI,*args],cwd=root,env=env,input=data,capture_output=True,timeout=25)
    def compile_bad(source,permissions,error,extra=()):
        src.write_text(source);manifest.write_text(permissions)
        r=call("check","--format","json",*extra)
        check(r.returncode!=0 and error.encode() in r.stdout+r.stderr,(source,r.stdout,r.stderr))
    def build(source,permissions=grant,profile="release"):
        src.write_text(source);manifest.write_text(permissions)
        r=call("build","--profile",profile,"-o",str(app))
        check(r.returncode==0,r.stderr)
    def execute(args=(),env=base,data=b""):
        return subprocess.run([app,*args],env=env,input=data,capture_output=True,timeout=5)
    def denied(r):
        check(r.returncode==77 and r.stderr.strip()==b"TERN-R0504: process input denied or invalid",(r.returncode,r.stdout,r.stderr))
    args_code='''use std.io
use std.text
print(io.arg_count())
for i in 0..io.arg_count() {
    let t=io.arg(i)
    print(text.bytes(t))
    text.print(t)
}
assert(text.live()==0)
'''
    stdin_code='''use std.io
use std.text
fn f(){
    let t=io.read_stdin()
    print(text.bytes(t))
    print(text.chars(t))
    text.print(t)
}
f()
assert(text.live()==0)
'''
    for code,perms in [
        (args_code,""),(args_code,'[permissions]\nprocess_args=false'),
        (args_code,'[permissions]\nstdin_read=true'),
        (stdin_code,""),(stdin_code,'[permissions]\nstdin_read=false'),
        (stdin_code,'[permissions]\nprocess_args=true'),
        (args_code,'[permissions]\nprocess_args="true"'),
        (stdin_code,'[permissions]\nstdin_read=1')]:
        compile_bad(code,perms,"TERN-E0403")
    for expr in ['io.arg_count(1)','io.arg()','io.arg(0,1)','io.read_stdin(1)']:
        compile_bad('use std.io\nprint('+expr+')',grant,"TERN-E0204")
    compile_bad('use std.io\nlet t=io.arg("0")',grant,"TERN-E0201")
    compile_bad('use std.io\nlet t=io.arg(0)\nlet u=t',grant,"TERN-E0212")
    compile_bad('use std.io\nlet t=io.read_stdin()\nlet u=t',grant,"TERN-E0212")
    for source in [args_code,stdin_code]:
        compile_bad(source,grant,"TERN-E0402",("--target","wasm"))
    for helper in ['fn helper()->Int=io.arg_count()','fn helper()->Int {let t=io.read_stdin()\nreturn 0}']:
        compile_bad('use std.io\nuse std.task\n'+helper+'\nasync fn a(){let n=helper()}\nprint(task.run(a))',grant+'task_schedule=true\n',"TERN-E0220")
        compile_bad('use std.io\nuse std.db\n'+helper+'\nfn tx()->Int=helper()\nassert(db.open_store("notes")==0)\nprint(db.transaction(tx))',grant+'database_store="notes"\n',"TERN-E0241")
        compile_bad('use std.io\nuse std.http\n'+helper+'\nfn h(id:Int)->Int=helper()\nprint(http.serve_routes(8094,1,"GET","/x",h))',grant+'network_listen=["127.0.0.1:8094"]\n',"TERN-E0403")
        compile_bad('use std.io\nuse std.http\n'+helper+'\nfn h()->String {let n=helper()\nreturn "x"}\nprint(http.serve_route(8094,"/x",h,1))',grant+'network_listen=["127.0.0.1:8094"]\n',"TERN-E0403")
    # On native both compiler and OS main preserve exact values including
    # shell metacharacters as ordinary data. No executable path is counted.
    values=["Halo 🌊","","a b","--flag","$(not-a-command)","line\nnext","é"]
    def expected(values):
        return (str(len(values))+"\n"+"".join(f"{len(x.encode())}\n{x}\n" for x in values)).encode()
    for profile in ["debug","release","size"]:
        build(args_code,profile=profile)
        r=execute(values,ARGS)
        check(r.returncode==0 and r.stdout==expected(values),(r.stdout,r.stderr))
    r=execute([],ARGS);check(r.returncode==0 and r.stdout==b"0\n")
    r=execute(["x"]*64,ARGS);check(r.returncode==0 and r.stdout==expected(["x"]*64))
    r=execute(["é"*8192]*4,ARGS);check(r.returncode==0 and r.stdout==expected(["é"*8192]*4))
    for vals in [["x"]*65,["x"*16385],["x"*16384]*4+["z"],[b"\xff"],[b"\xed\xa0\x80"]]:
        r=execute(vals,ARGS);denied(r);check(r.stdout==b"")
    for env in [base,{**base,"TERN_ALLOW_ARGS":"0"},{**base,"TERN_ALLOW_ARGS":"01"},{**base,"TERN_ALLOW_ARGS":"true"}]:
        r=execute(["synthetic"],env);denied(r);check(r.stdout==b"")
    r=call("run","--",*values,env=ARGS)
    check(r.returncode==0 and r.stdout==expected(values),(r.stdout,r.stderr))
    r=call("run","--",b"\xff",env=ARGS);denied(r);check(r.stdout==b"")
    r=call("build","--","not-an-option");check(r.returncode!=0)
    r=call("check","--","not-an-option");check(r.returncode!=0)
    r=call("context");check(r.returncode==0,r.stderr)
    ctx=json.loads(r.stdout)
    check("process.args" in ctx["effects"]["required"])
    check({"io.arg","io.arg_count"}<={x["op"] for x in ctx["text_ir"]})
    # arg_count alone links the optional runtime even when no owned Text is used.
    build('use std.io\nprint(io.arg_count())','[permissions]\nprocess_args=true\n')
    check(execute(["one","two"],ARGS).stdout==b"2\n")
    ir=call("ir").stdout
    check(b"define i32 @main(i32 %argc, ptr %argv)" in ir and b"call void @tern_io_init_args" in ir)
    for index in [-1,0,9223372036854775807]:
        build(f'use std.io\nlet t=io.arg({index})')
        denied(execute([],ARGS))
    # Repeat imports to verify owner cleanup and independent fresh values.
    build('''use std.io
use std.text
for i in 0..1200 {
    let a=io.arg(0)
    let b=io.arg(0)
    assert(text.live()==2)
    assert(text.equals(a,"hello"))
    assert(text.equals(b,"hello"))
}
assert(text.live()==0)
print("ok")''')
    r=execute(["hello"],ARGS);check(r.returncode==0 and r.stdout==b"ok\n",r.stderr)
    build(stdin_code,'[permissions]\nstdin_read=true\n')
    for value,chars in [(b"",0),("Halo 🌊".encode(),6),(b"x"*65536,65536),(("é"*32768).encode(),32768)]:
        r=execute(env=STDIN,data=value)
        check(r.returncode==0 and r.stdout==f"{len(value)}\n{chars}\n".encode()+value+b"\n",(r.stdout[:80],r.stderr))
    for value in [b"x"*65537,b"a\x00b",b"\xff",b"\xed\xa0\x80"]:
        r=execute(env=STDIN,data=value);denied(r);check(r.stdout==b"")
    for env in [base,{**base,"TERN_ALLOW_STDIN":"0"},{**base,"TERN_ALLOW_STDIN":"01"},{**base,"TERN_ALLOW_STDIN":"yes"}]:
        r=execute(env=env,data=b"synthetic");denied(r);check(r.stdout==b"")
    r=call("context");check(r.returncode==0,r.stderr)
    ctx=json.loads(r.stdout);check("io.stdin" in ctx["effects"]["required"] and any(x["op"]=="io.read_stdin" for x in ctx["text_ir"]))
    r=call("run",env=STDIN,data=b"line\n");check(r.returncode==0 and r.stdout==b"5\n5\nline\n\n",(r.stdout,r.stderr))
    # Re-read after EOF is empty, no hidden handle remains.
    build('''use std.io
use std.text
let a=io.read_stdin()
let b=io.read_stdin()
assert(text.bytes(a)==3)
assert(text.bytes(b)==0)
assert(text.live()==2)
text.print(a)
text.print(b)''')
    r=execute(env=STDIN,data=b"abc");check(r.returncode==0 and r.stdout==b"abc\n\n",r.stderr)
    # Both permissions remain independent, startup argument denial precedes app work.
    build('''use std.io
use std.text
let a=io.arg(0)
let b=io.read_stdin()
let c=text.concat(a,b)
text.print(c)
''')
    r=execute(["left"],BOTH,b"right");check(r.returncode==0 and r.stdout==b"leftright\n",r.stderr)
    denied(execute(["left"],ARGS,b"right"));denied(execute(["left"],STDIN,b"right"))
    # Optional combined runtime shares fresh Text values with native DB and FS.
    data=root/"data";data.mkdir(mode=0o700);f=data/"input.txt";f.write_text("file");f.chmod(0o600)
    build('''use std.io
use std.fs
use std.text
use std.db
let a=io.arg(0)
let b=io.read_stdin()
let c=fs.read_text("input.txt")
let d=text.concat(a,b)
let e=text.concat(d,c)
db.exec("CREATE TABLE items(value TEXT)")
assert(db.bind_text_owned("INSERT INTO items VALUES(?1)",e)==1)
let u=db.query_text("SELECT value FROM items")
text.print(u)''',grant+'filesystem_read=["input.txt"]\ndatabase_memory=true\n')
    r=execute(["arg"],{**BOTH,"TERN_ALLOW_FS_READ":"input.txt","TERN_FS_READ_DIR":str(data),"TERN_ALLOW_DB":"memory"},b"stdin")
    check(r.returncode==0 and r.stdout==b"argstdinfile\n",(r.stdout,r.stderr))
    # Real shipped examples.
    r=call("run",str(ROOT/"examples/cli/main.tern"),"--","Halo Tern","🌊","--literal",env=ARGS)
    check(r.returncode==0 and r.stdout=="Halo TernScript\n🌊\n--literal\n".encode(),(r.stdout,r.stderr))
    r=call("run",str(ROOT/"examples/cli/stdin/main.tern"),env=STDIN,data="Halo Tern 🌊".encode())
    check(r.returncode==0 and r.stdout=="14\n11\nHalo TernScript 🌊\n".encode(),(r.stdout,r.stderr))
    # Packages can't self-grant process input; root must grant transitive effects.
    pkg=root/"reader";pkg.mkdir()
    (pkg/"main.tern").write_text('use std.io\npub fn load()->Text=io.arg(0)')
    (pkg/"ternscript.toml").write_text('[project]\nname="reader"\nversion="1.0.0"\n[permissions]\nprocess_args=true\n')
    manifest.write_text('[project]\nname="app"\nversion="1.0.0"\n')
    src.write_text('use reader\nuse std.text\nlet t=reader.load()\ntext.print(t)')
    r=call("pkg","add","reader");check(r.returncode!=0,r.stdout)
    r=subprocess.run([CLI,"pkg","pack"],cwd=pkg,input=b"",capture_output=True,timeout=10);check(r.returncode!=0)
    (pkg/"ternscript.toml").write_text('[project]\nname="reader"\nversion="1.0.0"\n[permissions]\nstdin_read=true\n')
    check(call("pkg","add","reader").returncode!=0)
    (pkg/"ternscript.toml").write_text('[project]\nname="reader"\nversion="1.0.0"\n')
    r=call("pkg","add","reader");check(r.returncode==0,r.stderr)
    check(call("check","--format","json").returncode!=0)
    with manifest.open("a") as out:out.write('[permissions]\nprocess_args=true\n')
    r=call("run","--","from package",env=ARGS);check(r.returncode==0 and r.stdout==b"from package\n",(r.stdout,r.stderr))
print(f"PASS {checks} native CLI argument/stdin, limits, ownership, transitive permission and package checks")
