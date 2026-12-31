#!/usr/bin/env python3
"""Native std.json strict parse/query, shared HTTP parser and real example."""
import http.client
import json
import os
import pathlib
import socket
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
env={**base,"TERN_ALLOW_STDIN":"1"}
with tempfile.TemporaryDirectory() as tmp:
    root=pathlib.Path(tmp);src=root/"main.tern";manifest=root/"ternscript.toml";app=root/"app"
    grant="[permissions]\nstdin_read=true\n"
    prefix='use std.io\nuse std.json\nuse std.text\nlet doc=io.read_stdin()\n'
    def call(*args,env=base,data=b""):
        return subprocess.run([CLI,*args],cwd=root,env=env,input=data,capture_output=True,timeout=30)
    def build(source,perms=grant,profile="release"):
        src.write_text(source);manifest.write_text(perms)
        r=call("build","--profile",profile,"-o",str(app));check(r.returncode==0,(source,r.stderr))
    def execute(data=b"",e=env):
        return subprocess.run([app],env=e,input=data,capture_output=True,timeout=5)
    def deny(r):
        check(r.returncode==75 and r.stderr.strip()==b"TERN-R0505: invalid JSON document, path, type or limit",(r.returncode,r.stdout,r.stderr))
    def fail_compile(source,err,perms=grant,extra=()):
        src.write_text(source);manifest.write_text(perms)
        r=call("check","--format","json",*extra)
        check(r.returncode!=0 and err.encode() in r.stdout+r.stderr,(source,r.stdout,r.stderr))
    for expr in ['json.valid()','json.valid(doc,"")','json.get_int(doc)','json.get_text(doc,"",0)']:
        fail_compile(prefix+'print('+expr+')',"TERN-E0204")
    fail_compile(prefix+'print(json.valid("not Text"))',"TERN-E0211")
    fail_compile(prefix+'print(json.get_int(doc,0))',"TERN-E0201")
    fail_compile(prefix+'print(json.valid(text.new("null")))',"TERN-E0211")
    fail_compile(prefix+'let t=json.get_text(doc,"")\nlet u=t',"TERN-E0212")
    fail_compile(prefix+'let t=move(doc)\nprint(json.valid(doc))',"TERN-E0212")
    fail_compile('use std.json\nuse std.text\nuse std.task\nfn helper()->Bool{let t=text.new("null")\nwhile true{}\nreturn json.valid(t)}\nasync fn a(){let n=helper()}\nprint(task.run(a))',"TERN-E0220","[permissions]\ntask_schedule=true")
    # Later path evaluation must not be able to consume the first loaded owner.
    fail_compile('use std.json\nuse std.text\nfn consume(t:Text)->String=""\nlet doc=text.new("null")\nprint(json.exists(doc,consume(move(doc))))',"TERN-E0212","")
    source=prefix+'''assert(json.valid(doc))
assert(json.exists(doc,""))
assert(json.is_null(doc,"/null"))
assert(json.exists(doc,"/null"))
assert(!json.exists(doc,"/missing"))
assert(!json.exists(doc,"/null/x"))
assert(!json.is_null(doc,"/active"))
assert(json.get_int(doc,"/max")==9223372036854775807)
assert(json.get_int(doc,"/min")==-9223372036854775807-1)
assert(json.get_float(doc,"/fraction")==1.25)
assert(json.get_float(doc,"/array/0")==7.0)
assert(json.get_bool(doc,"/active"))
assert(json.get_int(doc,"/a~1b/~0")==9)
assert(json.get_int(doc,"/01")==5)
assert(json.get_int(doc,"/")==6)
assert(json.get_int(doc,"/%2F")==8)
assert(json.get_int(doc,"/a~01")==11)
assert(json.get_int(doc,"/array/0")==7)
assert(json.size(doc,"/array")==2)
assert(!json.exists(doc,"/array/2"))
assert(json.size(doc,"")==12)
borrow doc as loan {
    let t=json.get_text(loan,"/name")
    assert(text.equals(t,"Halo 🌊"))
    let q=json.quote(t)
    assert(json.valid(q))
    let r=json.get_text(q,"")
    assert(text.equals(r,"Halo 🌊"))
    assert(text.live()==4)
}
assert(text.live()==1)
print("ok")
'''
    sample={"null":None,"active":True,"max":2**63-1,"min":-2**63,"fraction":1.25,"a/b":{"~":9},"01":5,"":6,"%2F":8,"a~1":11,"array":[7,False],"name":"Halo 🌊"}
    payload=json.dumps(sample,ensure_ascii=False).encode()
    for profile in ["debug","release","size"]:
        build(source,profile=profile)
        r=execute(payload);check(r.returncode==0 and r.stdout==b"ok\n",(r.stdout,r.stderr))
    r=call("context");check(r.returncode==0,r.stderr)
    ctx=json.loads(r.stdout)
    check({"json.valid","json.exists","json.get_int","json.get_float","json.get_bool","json.get_text","json.quote","json.size","json.is_null"}<={x["op"] for x in ctx["text_ir"]})
    # valid() consistently parses *all* input, duplicate keys including escaped
    # spellings and nested objects, exact structural limits.
    build(prefix+"print(json.valid(doc))")
    def valid(data,want):
        r=execute(data)
        check(r.returncode==0 and r.stdout==(b"true\n" if want else b"false\n"),(data[:80],r.stdout,r.stderr))
    for data in [b"null",b"true",b"false",b"0",b"-0",b"1.0",b"1e0",b'"x"',b'{"a":1}',b"[]",b"{}",b' {"x":"\\u0000"} \n',b'{"u":"\\ud83c\\udf0a"}',b'"'+b"x"*65534+b'"']:
        valid(data,True)
    for data in [b"",b" ",b"NaN",b"Infinity",b"1e400",b"01",b"1 2",b"null trailing",b"[1,]",b'{"a":1,}',b'{"a":1,"a":2}',b'{"a":1,"\\u0061":2}',b'{"ignored":{"x":1,"x":2},"wanted":1}',b'"\\x"',b'"\\ud800"',b'"\\udc00"',b'"line\nnext"']:
        valid(data,False)
    for depth in [32,33]:
        valid(b"["*depth+b"0"+b"]"*depth,depth==32)
    for n in [128,129]:
        valid(json.dumps({f"k{i}":i for i in range(n)}).encode(),n==128)
    for n in [1024,1025]:
        valid(json.dumps([0]*n).encode(),n==1024)
    for n in [1015,1016]:
        valid(json.dumps([[0]*1024]*7+[[0]*n],separators=(",",":")).encode(),n==1015)
    # Oversize Text made by native application, not restricted by stdin input.
    build('use std.json\nuse std.text\nvar doc=text.new("\\\"")\nfor i in 0..65 {text.append(doc,"'+"x"*1024+'")}\ntext.append(doc,"\\\"")\nprint(json.valid(doc))',"")
    r=execute();check(r.returncode==0 and r.stdout==b"false\n",r.stderr)
    # Exact integer vs floating conversion. Float accepts JSON number only.
    build(prefix+'print(json.get_int(doc,""))')
    for value in [0,2**63-1,-2**63,9007199254740993]:
        r=execute(str(value).encode());check(r.returncode==0 and r.stdout==f"{value}\n".encode(),r.stderr)
    for data in [b"-0",b"1.0",b"1e0",b"9223372036854775808",b"-9223372036854775809",b'"1"',b"true",b"null",b"[]",b"{}",b"1 2"]:
        deny(execute(data))
    build(prefix+'assert(json.get_float(doc,"")==1.25)\nprint("ok")')
    check(execute(b"1.25").stdout==b"ok\n")
    for data in [b'"1.25"',b"true",b"null",b"[]"]:
        deny(execute(data))
    # Path syntax and lookup, including escaped slash/tilde, empty member, unicode.
    # Dynamic path comes from independent stdin-free argv; no Text string casting.
    for path,data,expected in [("/"+"x"*255,{("x"*255):1},True),("/"+"x"*256,{("x"*256):1},None),("/🌊",{"🌊":1},True),("/a~2",{},None),("/missing/~2",{},None),("a",{"a":1},None),("/a/01",{"a":[1]},None),("/a/-1",{"a":[1]},None),("/a/18446744073709551616",{"a":[1]},None),("/a/1",{"a":[1]},False),("/a/b",{"a":9},False),("/a/-1",{"a":{"-1":1}},True),("/a~1b",{"a/b":1},True)]:
        build(prefix+'print(json.exists(doc,'+json.dumps(path,ensure_ascii=False)+'))')
        r=execute(json.dumps(data,ensure_ascii=False).encode())
        if expected is None:deny(r)
        else:check(r.returncode==0 and r.stdout==(b"true\n" if expected else b"false\n"),(path,r.stdout,r.stderr))
    for n in [16,17]:
        build(prefix+'print(json.exists(doc,"'+"/x"*n+'"))')
        data=1
        for _ in range(n):data={"x":data}
        r=execute(json.dumps(data).encode())
        if n==16:check(r.returncode==0 and r.stdout==b"true\n")
        else:deny(r)
    build(prefix+'print(json.exists(doc,"/wanted"))')
    deny(execute(b'{"ignored":{"x":1,"x":2},"wanted":1}'))
    # Missing and wrong types for all typed getters; only exists returns false.
    for op in ["get_int","get_float","get_bool","get_text","size","is_null"]:
        stmt='let result=json.'+op+'(doc,"/missing")\n'+('text.print(result)' if op=="get_text" else 'print(result)')
        build(prefix+stmt)
        deny(execute(b'{"present":true}'))
    for op,data in [("get_bool",b'"true"'),("get_text",b"null"),("get_text",b'"\\u0000"'),("size",b'"str"'),("size",b"17")]:
        build(prefix+'let result=json.'+op+'(doc,"")\n'+('text.print(result)' if op=="get_text" else 'print(result)'))
        deny(execute(data))
    # JSON quote roundtrip, independently-owned exact UTF8 including control chars.
    build(prefix+'let encoded=json.quote(doc)\nassert(json.valid(encoded))\nlet decoded=json.get_text(encoded,"")\ntext.print(decoded)')
    raw='quote " backslash \\ newline\n tab\t 🌊'.encode()
    r=execute(raw);check(r.returncode==0 and r.stdout==raw+b"\n",r.stderr)
    deny(execute(b"\n"*32768))
    # Repeated queries create fresh owners and clean lexical scope.
    build(prefix+'''for i in 0..1200 {
    let a=json.get_text(doc,"/name")
    assert(text.live()==2)
    assert(text.equals(a,"ok"))
}
assert(text.live()==1)
print("done")''')
    r=execute(b'{"name":"ok"}');check(r.returncode==0 and r.stdout==b"done\n",r.stderr)
    # DB + JSON + stdin share one runtime.
    build(prefix+'''use std.db
let name=json.get_text(doc,"/name")
db.exec("CREATE TABLE items(value TEXT)")
assert(db.bind_text_owned("INSERT INTO items VALUES(?1)",name)==1)
let out=db.query_text("SELECT value FROM items")
text.print(out)''',grant+'database_memory=true\n')
    r=execute('{"name":"🌊"}'.encode(),{**env,"TERN_ALLOW_DB":"memory"});check(r.returncode==0 and r.stdout=="🌊\n".encode(),r.stderr)
    # Real shipped example.
    r=call("run",str(ROOT/"examples/json_parser/main.tern"),env=env,data=b'{"user":{"name":"Halo","id":9223372036854775807},"active":true,"tags":["native","json"]}')
    check(r.returncode==0 and r.stdout==b'"Halo"\n9223372036854775807\ntrue\n2\n',(r.stdout,r.stderr))
    # Native HTTP Text handler uses the same strict parser and owned runtime.
    with socket.socket() as sock:
        sock.bind(("127.0.0.1",0));port=sock.getsockname()[1]
    build(f'''use std.http
use std.json
use std.text
fn handle(id:Int,doc:Text)->Text {{
    if json.valid(doc) {{return json.get_text(doc,"/name")}}
    return text.new("invalid JSON")
}}
print(http.serve_routes({port},2,"POST_TEXT","/parse",handle))
assert(text.live()==0)''',f'[permissions]\nnetwork_listen=["127.0.0.1:{port}"]\n')
    proc=subprocess.Popen([app],env={**base,"TERN_ALLOW_LISTEN":f"127.0.0.1:{port}","TERN_HTTP_HANDLER_FUEL":"100"},stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    try:
        check(b"listening" in proc.stderr.readline())
        for doc,expected in [('{"name":"Halo 🌊"}',"Halo 🌊"),('{"name":"first","name":"second"}',"invalid JSON")]:
            conn=http.client.HTTPConnection("127.0.0.1",port,timeout=5)
            conn.request("POST","/parse/1",body=json.dumps({"text":doc}).encode(),headers={"Content-Type":"application/json"})
            res=conn.getresponse();check(res.status==200 and json.loads(res.read())==expected);conn.close()
        out,err=proc.communicate(timeout=5);check(proc.returncode==0 and out==b"0\n",(out,err))
    finally:
        if proc.poll() is None:proc.kill();proc.wait()
print(f"PASS {checks} bounded native JSON parse/query, pointer, type, ownership and combined runtime checks")
