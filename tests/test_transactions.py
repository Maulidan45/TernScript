#!/usr/bin/env python3
"""Persistent application transactions: atomic multi-statement commit/rollback and restrictions."""
import pathlib,tempfile,subprocess,os,json,hashlib,socket,http.client
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
count=0
def check(ok,detail=None):
 global count
 assert ok,detail
 count+=1
OPEN='assert(db.open_store("ledger")==0)\n'
INIT='let migrated=db.migrate(1,"CREATE TABLE accounts(id INTEGER PRIMARY KEY,balance INTEGER NOT NULL CHECK(typeof(balance)=\'integer\' AND balance>=0)); INSERT INTO accounts VALUES (1,100),(2,0); CREATE TABLE audit(label TEXT)")\n'
def env_for(directory,grant="ledger"):
 env={k:v for k,v in os.environ.items() if k not in ("TERN_ALLOW_DB","TERN_ALLOW_DB_STORE","TERN_DB_STORE_DIR","TERN_ALLOW_LISTEN")}
 if grant is not None:env["TERN_ALLOW_DB_STORE"]=grant
 env["TERN_DB_STORE_DIR"]=str(directory)
 return env
def run(directory,source,expect=None,error=None,trap=None,manifest='database_store="ledger"',grant="ledger",profile="release",extra=None,target=None):
 with tempfile.TemporaryDirectory() as d:
  p=pathlib.Path(d);f=p/"main.tern";f.write_text("use std.db\n"+source)
  (p/"ternscript.toml").write_text("[permissions]\n"+manifest+"\n")
  env=env_for(directory,grant)
  if extra:env.update(extra)
  cmd=[CLI,"check",f] if error else [CLI,"run",f,"--profile",profile]
  if target:cmd+=["--target",target]
  r=subprocess.run(cmd,env=env,capture_output=True,text=True,timeout=20)
  if error:check(r.returncode!=0 and error in r.stdout+r.stderr,(source,r))
  elif trap:check(r.returncode==72 and trap in r.stderr,(source,r))
  else:check(r.returncode==0 and r.stdout==expect,(source,r))
def sha(path):return hashlib.sha256(path.read_bytes()).hexdigest()
with tempfile.TemporaryDirectory() as directory:
 p=pathlib.Path(directory);store=p/"ledger.terndb"
 run(directory,OPEN+INIT+'print(db.query("SELECT sum(balance) FROM accounts"))',"100\n")
 start=sha(store)
 # Nonzero rollback even after multiple writes/read-your-writes, no snapshot change.
 run(directory,'''fn reject(amount:Int)->Int {
 assert(db.bind_int("UPDATE accounts SET balance=balance-?1 WHERE id=1",amount)==1)
 assert(db.query_int("SELECT balance FROM accounts WHERE id=?1",1)==90)
 assert(db.bind_int("UPDATE accounts SET balance=balance+?1 WHERE id=2",amount)==1)
 assert(db.query("SELECT sum(balance) FROM accounts")==100)
 return -7
}
'''+OPEN+'''print(db.transaction(10,reject))
print(db.query_int("SELECT balance FROM accounts WHERE id=?1",1))
''',"-7\n100\n")
 check(sha(store)==start)
 for profile,amount in [("debug",10),("size",20),("release",5)]:
  before=sha(store)
  run(directory,'''use std.text
fn transfer(amount:Int,dst:Int)->Int {
    assert(db.bind_int("UPDATE accounts SET balance=balance-?1 WHERE id=1",amount)==1)
    assert(db.bind2_int("UPDATE accounts SET balance=balance+?1 WHERE id=?2",amount,dst)==1)
    let label=text.new("Halo 🌊")
    assert(db.bind_text_owned("INSERT INTO audit VALUES (?1)",label)==1)
    assert(db.query("SELECT sum(balance) FROM accounts")==100)
    assert(db.version()==1)
    return 0
}
'''+OPEN+f'''print(db.transaction({amount},2,transfer))
assert(text.live()==0)
print(db.query("SELECT sum(balance) FROM accounts"))
''',"0\n100\n",profile=profile)
  check(sha(store)!=before)
 run(directory,'''use std.text
'''+OPEN+'''print(db.query_int("SELECT balance FROM accounts WHERE id=?1",1))
print(db.query_int("SELECT balance FROM accounts WHERE id=?1",2))
print(db.query("SELECT count(*) FROM audit"))
let label=db.query_text("SELECT label FROM audit LIMIT 1")
text.print(label)
''',"65\n35\n3\nHalo 🌊\n")
 before=sha(store)
 # Zero args and positive rollback status.
 run(directory,'''fn undo()->Int {
 db.exec("DELETE FROM audit")
 assert(db.query("SELECT count(*) FROM audit")==0)
 return 99
}
'''+OPEN+'''print(db.transaction(undo))
print(db.query("SELECT count(*) FROM audit"))
''',"99\n3\n")
 check(sha(store)==before)
 # Successful zero args then restart confirms actual commit.
 run(directory,'''fn commit()->Int {
 assert(db.bind_text("INSERT INTO audit VALUES (?1)","committed")==1)
 return 0
}
'''+OPEN+'''print(db.transaction(commit))
print(db.query("SELECT count(*) FROM audit"))
''',"0\n4\n")
 check(sha(store)!=before)
 before=sha(store)
 # User SQL cannot commit, rollback, savepoint, DDL or mutate migration metadata;
 # preceding changes must remain unpersisted even when process exits fatally.
 for sql in ["INSERT INTO missing VALUES (1)","UPDATE accounts SET balance=-1 WHERE id=1","COMMIT","ROLLBACK","SAVEPOINT forbidden","CREATE TABLE blocked(id INT)","DELETE FROM __tern_migrations"]:
  code='fn fail()->Int {\n db.exec("UPDATE accounts SET balance=balance-1 WHERE id=1")\n db.exec('+json.dumps(sql)+')\n return 0\n}\n'+OPEN+'print(db.transaction(fail))'
  run(directory,code,trap="TERN-R0301")
  check(sha(store)==before,sql)
 # Operation cap: no partial snapshot with actual >256 operations.
 many='fn too_many()->Int {\n db.exec("UPDATE accounts SET balance=balance-1 WHERE id=1")\n'+'\n'.join('db.query("SELECT 1")' for _ in range(256))+'\n return 0\n}\n'
 run(directory,many+OPEN+'print(db.transaction(too_many))',trap="operation budget exceeded")
 check(sha(store)==before)
 run(directory,OPEN+'print(db.query_int("SELECT balance FROM accounts WHERE id=?1",1))\nprint(db.query("SELECT count(*) FROM audit"))',"65\n4\n")
 # Wrong operator grant and before initialization.
 for grant in (None,"wrong"):
  run(directory,'fn f()->Int=0\n'+OPEN+'print(db.transaction(f))',trap="denied",grant=grant)
  check(sha(store)==before)
 run(directory,'fn f()->Int=0\nprint(db.transaction(f))\n'+OPEN,trap="open_store must precede transaction")
 # Lazy memory database cannot activate application transaction.
 run(directory,'fn f()->Int=0\ndb.exec("CREATE TABLE memory_x(id INT)")\nprint(db.transaction(f))\n'+OPEN,manifest='database_memory=true\ndatabase_store="ledger"',extra={"TERN_ALLOW_DB":"memory"},trap="idle initialized persistent store")
 check(sha(store)==before)
 # Static callback checking for nested or unsafe effects and CPU call graph.
 for code,error in [
  ('fn z()->Int=0\nfn x()->Int=db.transaction(z)\n'+OPEN+'print(db.transaction(x))',"TERN-E0241"),
  ('fn x()->Int=db.open_store("ledger")\n'+OPEN+'print(db.transaction(x))',"TERN-E0241"),
  ('fn migrate_other()->Int=db.migrate(2,"CREATE TABLE other(x INT)")\nfn x()->Int=migrate_other()\n'+OPEN+'print(db.transaction(x))',"TERN-E0241"),
  ('fn r(n:Int)->Int {if n==0 {return 0}\nreturn r(n-1)}\n'+OPEN+'print(db.transaction(2,r))',"TERN-E0241"),
  ('fn a()->Int=b()\nfn b()->Int=a()\n'+OPEN+'print(db.transaction(a))',"TERN-E0241"),
  ('fn a()->Int {for i in 0..2 {print(i)}\nreturn 0}\n'+OPEN+'print(db.transaction(a))',"TERN-E0241"),
  ('use std.http\nfn a()->Int=http.serve(9123,"x",1)\n'+OPEN+'print(db.transaction(a))',"TERN-E0241"),
  ('use std.task\nasync fn worker(){}\nfn a()->Int=task.run(worker)\n'+OPEN+'print(db.transaction(a))',"TERN-E0241"),
  ('use std.task\nasync fn a(){}\n'+OPEN+'print(db.transaction(a))',"TERN-E0241"),
  ('fn a()->String="wrong"\n'+OPEN+'print(db.transaction(a))',"TERN-E0201"),
  ('fn a(n:Int)->Int=n\n'+OPEN+'print(db.transaction(a))',"TERN-E0204"),
  ('fn a(n:Int)->Int=n\n'+OPEN+'print(db.transaction("x",a))',"TERN-E0201"),
  ('fn a()->Int=0\n'+OPEN+'print(db.transaction(1,2,3,a))',"TERN-E0204"),
 ]:run(directory,code,error=error)
 run(directory,'fn a()->Int=0\nprint(db.transaction(a))',error="TERN-E0403",manifest="database_memory=true")
 run(directory,'fn a()->Int=0\n'+OPEN+'print(db.transaction(a))',error="TERN-E0402",target="wasm")
# Real HTTP typed transfer with two updates + owned Text audit insert, rollback on insufficient balance,
# then restart and retrieve durable account values.
with tempfile.TemporaryDirectory() as d:
 p=pathlib.Path(d);store=p/"store";store.mkdir(mode=0o700)
 with socket.socket() as sock:sock.bind(("127.0.0.1",0));port=sock.getsockname()[1]
 (p/"ternscript.toml").write_text(f'[permissions]\ndatabase_store="ledger"\nnetwork_listen=["127.0.0.1:{port}"]\n')
 source=(ROOT/"examples/ledger_transaction/main.tern").read_text().replace("8099",str(port))
 f=p/"main.tern";exe=p/"server"
 def request(method,path,body=None):
  c=http.client.HTTPConnection("127.0.0.1",port,timeout=4)
  c.request(method,path,body=body,headers={"Content-Type":"application/json"} if body else {})
  r=c.getresponse();out=(r.status,json.loads(r.read()));c.close();return out
 env={**env_for(store),"TERN_ALLOW_LISTEN":f"127.0.0.1:{port}"}
 for phase,limit in [(0,4),(1,1)]:
  f.write_text(source.replace(",100,",f",{limit},"))
  subprocess.run([CLI,"build",f,"-o",exe],check=True)
  proc=subprocess.Popen([exe],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
  try:
   assert "listening" in proc.stderr.readline()
   if phase==0:
    check(request("POST","/transfer/1",b'{"amount":25,"destination":2}')==(200,{"status":0,"total":100,"source":75}))
    h=sha(store/"ledger.terndb")
    check(request("POST","/transfer/1",b'{"amount":500,"destination":2}')==(200,{"status":3,"total":100,"source":75}))
    check(sha(store/"ledger.terndb")==h)
    check(request("POST","/transfer/1",b'{"amount":3,"destination":99}')==(200,{"status":2,"total":100,"source":75}))
   check(request("GET","/balance/0")== (200,{"status":0,"total":100,"source":75}))
   out,err=proc.communicate(timeout=4);check(proc.returncode==0 and out=="0\n",(out,err))
  finally:
   if proc.poll() is None:proc.kill();proc.wait()
 run(store,OPEN+'print(db.query("SELECT count(*) FROM audit"))',"1\n")
print(f"{count} atomic persistent transaction commit/rollback/restart/effect/budget and live HTTP checks passed")
