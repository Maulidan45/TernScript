#!/usr/bin/env python3
"""Owned Text/SQLite: typed compiler, prepared bindings, strict result and durable HTTP."""
import pathlib, subprocess, tempfile, os, json, socket, http.client
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
checks=0
def check(ok,detail=None):
 global checks
 assert ok,detail
 checks+=1
def clean_env():
 return {k:v for k,v in os.environ.items() if k not in ("TERN_ALLOW_DB","TERN_ALLOW_DB_STORE","TERN_DB_STORE_DIR","TERN_ALLOW_LISTEN")}
def run(source,expected=None,trap=None,error=None,target=None,grant=True,profile="release"):
 with tempfile.TemporaryDirectory() as d:
  p=pathlib.Path(d);file=p/"main.tern"
  file.write_text("use std.text\nuse std.db\n"+source,encoding="utf8")
  (p/"ternscript.toml").write_text("[permissions]\ndatabase_memory=true\n")
  cmd=["check"] if error else ["run","--profile",profile]
  if target:cmd+=["--target",target]
  env=clean_env()
  if grant:env["TERN_ALLOW_DB"]="memory"
  r=subprocess.run([CLI,*cmd,file],env=env,capture_output=True,text=True,timeout=20)
  if error:check(r.returncode!=0 and error in r.stdout+r.stderr,(source,r))
  elif trap:check(r.returncode in (72,75) and trap in r.stderr,(source,r))
  else:check(r.returncode==0 and r.stdout==expected,(source,r))
for profile in ("debug","release","size"):
 run('''db.exec("CREATE TABLE notes(id INTEGER PRIMARY KEY, body TEXT NOT NULL)")
var message=text.new("O'Reilly; DROP TABLE notes; 🌊漢é")
assert(db.bind_int_text("INSERT INTO notes VALUES (?1,?2)",10,message)==1)
assert(text.live()==1)
borrow message as loan_value {
    let snapshot=db.query_text_owned("SELECT body FROM notes WHERE body=?1",loan_value)
    assert(text.equals(snapshot,"O'Reilly; DROP TABLE notes; 🌊漢é"))
    assert(text.live()==2)
}
assert(text.live()==1)
text.append(message," changed")
let from_db=db.query_text_int("SELECT body FROM notes WHERE id=?1",10)
assert(text.equals(from_db,"O'Reilly; DROP TABLE notes; 🌊漢é"))
assert(db.query("SELECT count(*) FROM notes")==1)
assert(db.bind_text_owned("INSERT INTO notes(body) VALUES (?1)",message)==1)
let current=db.query_text("SELECT body FROM notes WHERE id=11")
text.print(current)
assert(text.live()==3)
''',"O'Reilly; DROP TABLE notes; 🌊漢é changed\n",profile=profile)
run('''fn get()->Text {
    return db.query_text("SELECT '🌊'")
}
fn use_it(t:Text)->Int=text.chars(t)
assert(use_it(get())==1)
assert(text.live()==0)
for i in 0..2048 {
    let t=db.query_text("SELECT 'x'")
    assert(text.live()==1)
}
assert(text.live()==0)
print("ok")
''',"ok\n")
run('''var v=text.new("")
borrow mut v as edit {
    text.append(edit,"🌊")
    db.exec("CREATE TABLE notes(body TEXT)")
    assert(db.bind_text_owned("INSERT INTO notes VALUES (?1)",edit)==1)
    let snapshot=db.query_text_owned("SELECT body FROM notes WHERE body=?1",edit)
    text.print(snapshot)
}
assert(text.live()==1)
''',"🌊\n")
run('let t=db.query_text("SELECT \'\'")\nassert(text.bytes(t)==0)\nprint("empty")',"empty\n")
run('''db.exec("CREATE TABLE notes(body TEXT)")
var v=text.new("a")
for i in 0..16 {text.append_text(v,v)}
assert(text.bytes(v)==65536)
assert(db.bind_text_owned("INSERT INTO notes VALUES (?1)",v)==1)
let res=db.query_text("SELECT body FROM notes")
assert(text.bytes(res)==65536)
assert(text.live()==2)
print("bounded")
''',"bounded\n")
# Exact result class, row and column count; read-only queries only.
for query in ["SELECT 1","SELECT 1.5","SELECT NULL","SELECT X'666F6F'","SELECT CAST(X'FF' AS TEXT)","SELECT CAST(X'610062' AS TEXT)","SELECT 'x' WHERE 0","SELECT 'x' UNION ALL SELECT 'y'","SELECT 'x','y'","SELECT 'x'; SELECT 'y'","SELECT * FROM missing"]:
 run('let out=db.query_text('+json.dumps(query)+')',trap="TERN-R0301")
run('''db.exec("CREATE TABLE notes(body TEXT)")
let v=text.new("x")
db.bind_text_owned("INSERT INTO notes VALUES (?1)",v)
let t=db.query_text("DELETE FROM notes RETURNING body")
''',trap="TERN-R0301")
run('''db.exec("CREATE TABLE notes(body TEXT)")
var v=text.new("a")
for i in 0..17 {text.append_text(v,v)}
db.bind_text_owned("INSERT INTO notes VALUES (?1)",v)
''',trap="Text bridge payload exceeds budget")
run('''db.exec("CREATE TABLE notes(body TEXT)")
var v=text.new("a")
for i in 0..16 {text.append_text(v,v)}
db.bind_text_owned("INSERT INTO notes VALUES (?1)",v)
let t=db.query_text("SELECT body || body FROM notes")
''',trap="TERN-R0301")
run('let t=db.query_text("SELECT \'x\'")',trap="memory database permission denied",grant=False)
run('let t=text.new("x")\ndb.bind_text_owned("SELECT ?1",t)',trap="memory database permission denied",grant=False)
# Type, affine lifetime, effect and Wasm rejection.
for code,err in [
 ('let t=text.new("x")\nlet c=db.query_text(t)','TERN-E0201'),
 ('db.bind_text_owned("SELECT ?1","x")','TERN-E0211'),
 ('db.bind_int_text("SELECT ?1,?2",1,text.new("x"))','TERN-E0211'),
 ('let t=text.new("x")\nlet c=move(t)\ndb.bind_text_owned("SELECT ?1",t)','TERN-E0212'),
 ('var t=text.new("x")\nborrow t as r {db.bind_text_owned("SELECT ?1",t)}','TERN-E0212'),
 ('fn take(t:Text)->Int=text.bytes(t)\nlet t=text.new("x")\ndb.bind_int_text("SELECT ?1,?2",take(move(t)),t)','TERN-E0212'),
 ('db.query_text("SELECT \'x\'")','TERN-E0212'),
 ('let a=db.query_text("SELECT \'x\'")\nlet b=a','TERN-E0212'),
 ('let a=db.query_text("SELECT \'x\'")\nlet b=move(a)\ntext.print(a)','TERN-E0212'),
 ('use std.task\nasync fn f(){let t=db.query_text("SELECT \'x\'")}','TERN-E0220'),
 ('let t=text.new("a")\ndb.query_text_owned("SELECT ?1",t)','TERN-E0212'),
]:run(code,error=err)
run('let t=db.query_text("SELECT \'x\'")',error="TERN-E0402",target="wasm")
# Verify actual compiled typed instructions & effects.
with tempfile.TemporaryDirectory() as d:
 p=pathlib.Path(d)
 (p/"main.tern").write_text('use std.db\nlet t=db.query_text("SELECT \'x\'")')
 (p/"ternscript.toml").write_text("[permissions]\ndatabase_memory=true\n")
 ctx=json.loads(subprocess.check_output([CLI,"context",p/"main.tern"]))
 check(any(op["op"]=="db.query_text" and op["result"]=="Text" for op in ctx["text_ir"]),ctx["text_ir"])
# Durable real HTTP: write several user strings; close process; run GET server.
with tempfile.TemporaryDirectory() as d:
 p=pathlib.Path(d);store=p/"store";store.mkdir(mode=0o700)
 with socket.socket() as sock:sock.bind(("127.0.0.1",0));port=sock.getsockname()[1]
 (p/"ternscript.toml").write_text(f'[permissions]\ndatabase_store="notes"\nnetwork_listen=["127.0.0.1:{port}"]\n')
 files=[]
 for file,limit in [("main.tern",5),("read.tern",5)]:
  src=p/file;exe=p/(file+".bin")
  src.write_text((ROOT/"examples/persistent_notes"/file).read_text().replace("8097",str(port)).replace(",100)",f",{limit})"))
  subprocess.run([CLI,"build",src,"-o",exe],check=True)
  contract=p/(file+".json");contract.write_bytes(subprocess.check_output([CLI,"contracts",src]))
  files.append((exe,contract))
 env={**clean_env(),"TERN_ALLOW_DB_STORE":"notes","TERN_DB_STORE_DIR":str(store),"TERN_ALLOW_LISTEN":f"127.0.0.1:{port}"}
 denied=subprocess.run([files[0][0]],env={**env,"TERN_ALLOW_DB_STORE":"other"},capture_output=True,text=True,timeout=3)
 check(denied.returncode==72 and "denied" in denied.stderr,denied)
 payloads=["🌊漢é O'Reilly; DROP TABLE notes; --", "second \"note\"\n", ""]
 def request(method,idx,body=None):
  c=http.client.HTTPConnection("127.0.0.1",port,timeout=4)
  c.request(method,f"/notes/{idx}",body=body,headers={"Content-Type":"application/json"} if body is not None else {})
  r=c.getresponse();result=(r.status,r.read());c.close();return result
 def run_node(contract,idx,expected,post=False):
  script=p/"call.mjs"
  script.write_text(f"""import {{createContractClient}} from {json.dumps((ROOT/"targets/web/contract-client.mjs").as_uri())};
import {{readFileSync}} from "node:fs";
import {{strict as assert}} from "node:assert";
const c=createContractClient(JSON.parse(readFileSync({json.dumps(str(contract))},"utf8")), "http://127.0.0.1:{port}");
const result=await c.call(0,{idx},{json.dumps({"text":expected},ensure_ascii=False) if post else "undefined"});
assert.equal(result,{json.dumps(expected,ensure_ascii=False)});
""")
  subprocess.run(["node",script],check=True,timeout=10)
  check(True)
 for idx,(exe,contract) in enumerate(files):
  proc=subprocess.Popen([exe],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
  try:
   assert "listening" in proc.stderr.readline()
   if idx==0:
    # 3 writes + malformed rejected before handler + actual Node overwrite.
    for i,value in enumerate(payloads):
     status,body=request("POST",i,json.dumps({"text":value},ensure_ascii=False).encode())
     check(status==200 and json.loads(body)==value,(status,body))
    check(request("POST",0,b'{"text":"bad","text":"other"}')[0]==400)
    payloads[1]="updated 🌊 after SQL"
    run_node(contract,1,payloads[1],True)
   else:
    for i,value in enumerate(payloads):
     status,body=request("GET",i)
     check(status==200 and json.loads(body)==value,(status,body))
    check(request("GET",999)==(200,b'""'))
    run_node(contract,0,payloads[0])
   out,err=proc.communicate(timeout=5)
   check(proc.returncode==0 and out=="0\n",(out,err))
  finally:
   if proc.poll() is None:proc.kill();proc.wait()
print(f"{checks} native Text/SQLite ownership, strict query, grants and real durable HTTP checks passed")
