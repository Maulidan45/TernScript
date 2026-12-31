#!/usr/bin/env python3
"""Native persistent snapshot, migration rollback, capability and filesystem tests."""
import pathlib,tempfile,subprocess,os,hashlib,stat,socket,http.client,time,json
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
N=0
def check(cond,detail=None):
 global N
 assert cond,detail
 N+=1
def run(code,directory,grant="ledger",manifest='database_store="ledger"',extra_env=None,expect=None,error=False,check_only=False):
 with tempfile.TemporaryDirectory() as temp:
  p=pathlib.Path(temp);main=p/"main.tern"
  main.write_text("use std.db\n"+code,encoding="utf-8")
  if manifest is not None:(p/"ternscript.toml").write_text("[permissions]\n"+manifest+"\n")
  env=os.environ.copy()
  for k in ["TERN_ALLOW_DB","TERN_ALLOW_DB_STORE","TERN_DB_STORE_DIR"]:env.pop(k,None)
  if grant is not None:env["TERN_ALLOW_DB_STORE"]=grant
  if directory is not None:env["TERN_DB_STORE_DIR"]=str(directory)
  if extra_env:env.update(extra_env)
  r=subprocess.run([CLI,"check" if check_only else "run",main,"--format","json"],env=env,text=True,capture_output=True,timeout=20)
  if check_only and error:check(r.returncode!=0 and error in r.stdout+r.stderr,(code,r))
  elif error:check(r.returncode==72 and "TERN-R0301" in r.stderr,(code,r))
  else:check(r.returncode==0 and r.stdout==expect,(code,r))
  return r
OPEN='assert(db.open_store("ledger")==0)\n'
M1='CREATE TABLE entries(id INTEGER PRIMARY KEY, amount INTEGER NOT NULL); CREATE INDEX amount_idx ON entries(amount)'
M2='CREATE TABLE notes(id INTEGER PRIMARY KEY, label TEXT NOT NULL)'
def migrate(v,sql):return f'db.migrate({v},{json.dumps(sql,ensure_ascii=False)})'
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
with tempfile.TemporaryDirectory() as tmp:
 d=pathlib.Path(tmp);f=d/"ledger.terndb"
 run(OPEN+'print(db.version())\nprint('+migrate(1,M1)+')\nprint(db.version())\nprint(db.bind2_int("INSERT INTO entries VALUES (?1,?2)",1,20))\nprint(db.query("SELECT sum(amount) FROM entries"))',d,expect="0\n1\n1\n1\n20\n")
 check(f.read_bytes().startswith(b"TERNDB1\0"))
 check(stat.S_IMODE(f.stat().st_mode)==0o600 and f.stat().st_nlink==1)
 run(OPEN+'print('+migrate(1,M1)+')\nprint(db.version())\nprint(db.query2_int("SELECT count(*) FROM entries WHERE id=?1 AND amount=?2",1,20))',d,expect="0\n1\n1\n")
 a=sha(f)
 for sql in [M1+" ", "CREATE TABLE different(id INT)"]:
  run(OPEN+'print('+migrate(1,sql)+')',d,error=True);check(sha(f)==a)
 run(OPEN+'print('+migrate(3,M2)+')',d,error=True);check(sha(f)==a)
 run(OPEN+'print('+migrate(2,'CREATE TABLE partial(id INTEGER); INSERT INTO absent VALUES (1)')+')',d,error=True);check(sha(f)==a)
 run(OPEN+'print(db.query("SELECT count(*) FROM sqlite_master WHERE name=\\"partial\\""))'.replace('\\"partial\\"',"'partial'"),d,expect="0\n")
 run(OPEN+'print('+migrate(2,'CREATE TABLE partial(id INTEGER); COMMIT')+')',d,error=True);check(sha(f)==a)
 run(OPEN+'print('+migrate(2,M2)+')\nprint(db.bind_text("INSERT INTO notes(label) VALUES (?)","O\'Reilly; DROP TABLE notes"))\nprint(db.version())',d,expect="1\n1\n2\n")
 run(OPEN+'print('+migrate(2,M2)+')\nprint(db.query("SELECT count(*) FROM notes"))\nprint(db.query("SELECT length(label) FROM notes"))',d,expect="0\n1\n26\n")
 a=sha(f)
 for sql in [
  'UPDATE __tern_migrations SET sha256=\'bad\'',
  'DROP TABLE __TERN_MIGRATIONS',
  'CREATE TABLE unsolicited(id INT)',
  'BEGIN',
  'PRAGMA writable_schema=ON',
  'CREATE TEMP TABLE tempdata(id INT)',
  'ATTACH DATABASE "/tmp/tern-unauthorized.sqlite" AS outside',
  'SELECT load_extension("x")',
  'VACUUM INTO "/tmp/tern-unauthorized.sqlite"',
  'INSERT INTO entries VALUES (99,1); INSERT INTO entries VALUES (100,2)'
 ]:
  run(OPEN+f'print(db.exec({json.dumps(sql)}))',d,error=True);check(sha(f)==a,sql)
 run(OPEN+'print(db.query("SELECT count(*) FROM __tern_migrations"))',d,error=True)
 run(OPEN+'print('+migrate(3,"CREATE TABLE __TERN_X(id INT)") +')',d,error=True);check(sha(f)==a)
 run(OPEN+'print('+migrate(3,"DELETE FROM __tern_migrations") +')',d,error=True);check(sha(f)==a)
 run(OPEN+'print('+migrate(3,"PRAGMA writable_schema=ON") +')',d,error=True);check(sha(f)==a)
 huge="CREATE TABLE bulky(s TEXT); WITH RECURSIVE t(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM t WHERE i<750) INSERT INTO bulky SELECT '"+("x"*7000)+"' FROM t"
 run(OPEN+"print("+migrate(3,huge)+")",d,error=True);check(sha(f)==a)
 run(OPEN+'print(db.version())\nprint(db.query("SELECT count(*) FROM entries"))',d,expect="2\n1\n")
 # Runtime operator denial cannot alter snapshot.
 for grant in [None,"another"]:
  run(OPEN,d,grant=grant,error=True);check(sha(f)==a)
 run(OPEN,None,error=True)
 run(OPEN,".",error=True)
 # Tampering detects bad checksum, never overwrites damaged file.
 copy=f.read_bytes();bad=bytearray(copy);bad[-1]^=1;f.write_bytes(bad);a_bad=sha(f)
 run(OPEN,d,error=True);check(sha(f)==a_bad)
 f.write_bytes(copy)
 # Explicit mode switching after lazy memory initialization denied even if both grants.
 run('db.exec("CREATE TABLE memory_only(id INT)")\n'+OPEN,d,manifest='database_memory=true\ndatabase_store="ledger"',extra_env={"TERN_ALLOW_DB":"memory"},error=True)
 # Lock held by a serving process; independent process cannot open; releases at exit.
 with socket.socket() as sock:sock.bind(("127.0.0.1",0));port=sock.getsockname()[1]
 with tempfile.TemporaryDirectory() as b:
  p=pathlib.Path(b);src=p/"main.tern";exe=p/"app"
  src.write_text("use std.db\nuse std.http\n"+OPEN+f'\nprint(http.serve({port},"alive",1))')
  (p/"ternscript.toml").write_text(f'[permissions]\ndatabase_store="ledger"\nnetwork_listen=["127.0.0.1:{port}"]\n')
  subprocess.run([CLI,"build",src,"-o",exe],check=True,stdout=subprocess.DEVNULL)
  env={**os.environ,"TERN_ALLOW_DB_STORE":"ledger","TERN_DB_STORE_DIR":str(d),"TERN_ALLOW_LISTEN":f"127.0.0.1:{port}"}
  live=subprocess.Popen([exe],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
  try:
   assert "listening" in live.stderr.readline()
   run(OPEN,d,error=True)
   h=http.client.HTTPConnection("127.0.0.1",port,timeout=3);h.request("GET","/health");r=h.getresponse();check(r.status==200 and r.read()==b"OK");h.close()
   out,err=live.communicate(timeout=5);check(live.returncode==0 and out=="0\n",(out,err))
  finally:
   if live.poll() is None:live.kill();live.wait()
 run(OPEN+'print(db.version())',d,expect="2\n")
 # Store never leaves temp snapshots behind following normal commits.
 check(sorted(x.name for x in d.iterdir())==["ledger.lock","ledger.terndb"])
# Isolated directory/file adversarial cases; no real user files touched.
with tempfile.TemporaryDirectory() as tmp:
 p=pathlib.Path(tmp);real=p/"real";real.mkdir(mode=0o700)
 sentinel=p/"sentinel";sentinel.write_bytes(b"DO NOT CHANGE");sentinel.chmod(0o600);original=sha(sentinel)
 alias=p/"alias";alias.symlink_to(real,target_is_directory=True)
 run(OPEN,alias,error=True);check(not list(real.iterdir()))
 child=real/"child";child.mkdir(mode=0o700)
 run(OPEN,alias/"child",error=True);check(not list(child.iterdir()))
 run(OPEN,str(real)+"/../real",error=True)
 bad=p/"public";bad.mkdir(mode=0o755);run(OPEN,bad,error=True);check(not list(bad.iterdir()))
 run(OPEN,p/"nonexistent",error=True)
 # Snapshot symlink, hardlink, FIFO, oversized and unrecognized file.
 for kind in ["symlink","hardlink","fifo","oversize","foreign","permissions"]:
  d=p/kind;d.mkdir(mode=0o700);target=d/"ledger.terndb"
  if kind=="symlink":target.symlink_to(sentinel)
  elif kind=="hardlink":os.link(sentinel,target)
  elif kind=="fifo":os.mkfifo(target,0o600)
  elif kind=="oversize":target.touch(mode=0o600);os.truncate(target,5000000)
  else:target.write_bytes(b"foreign");target.chmod(0o644 if kind=="permissions" else 0o600)
  run(OPEN,d,error=True);check(sha(sentinel)==original)
 for kind in ["symlink","hardlink","fifo"]:
  d=p/("lock-"+kind);d.mkdir(mode=0o700);target=d/"ledger.lock"
  if kind=="symlink":target.symlink_to(sentinel)
  elif kind=="hardlink":os.link(sentinel,target)
  else:os.mkfifo(target,0o600)
  run(OPEN,d,error=True);check(sha(sentinel)==original)
 # First migration failure creates no data snapshot.
 d=p/"new";d.mkdir(mode=0o700)
 run(OPEN+"print("+migrate(1,"CREATE TABLE x(id INT); INSERT INTO missing VALUES(1)")+")",d,error=True)
 check(not (d/"ledger.terndb").exists())
# Compile-time literal and manifest protections.
for code,manifest,error in [
 (OPEN,None,"TERN-E0403"),
 (OPEN,'database_store="other"',"TERN-E0403"),
 (OPEN,'database_memory=true',"TERN-E0403"),
 ('db.open_store("../etc")','database_store="ledger"',"TERN-E0240"),
 ('let x="ledger"\ndb.open_store(x)','database_store="ledger"',"TERN-E0240"),
 (OPEN+'db.open_store("other")','database_store="ledger"',"TERN-E0403"),
 ('db.version()','database_store="ledger"',"TERN-E0403"),
 (OPEN+'let n=1\ndb.migrate(n,"CREATE TABLE x(id INT)")','database_store="ledger"',"TERN-E0240"),
 (OPEN+'db.migrate(0,"CREATE TABLE x(id INT)")','database_store="ledger"',"TERN-E0240"),
 (OPEN+'db.migrate(1,"")','database_store="ledger"',"TERN-E0240"),
 ('db.query("SELECT 1")','database_store="ledger"',"TERN-E0403"),
 (OPEN+'use std.task\nasync fn tasker(){db.open_store("ledger")}\nprint(task.run(tasker))','database_store="ledger"\ntask_schedule=true',"TERN-E0220"),
]:
 run(code,None,manifest=manifest,error=error,check_only=True)
print(f"{N} persistent TernDB capability, migration, restart, integrity and rollback checks passed")
