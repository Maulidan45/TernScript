#!/usr/bin/env python3
"""Actual native Windows NTFS durable TernDB snapshot/transaction checks."""
import hashlib, http.client, json, os, pathlib, socket, subprocess, sys, tempfile, time
assert os.name=="nt"
CLI=pathlib.Path(sys.argv[1]).resolve()
PRIVATE=pathlib.Path(os.environ["TERN_STORE_TEST_PRIVATE"])
base={k:v for k,v in os.environ.items() if not k.upper().startswith(("TERN_ALLOW_DB","TERN_DB_STORE_","TERN_ALLOW_LISTEN","TERN_HTTP_"))}
env=base|{"TERN_ALLOW_DB_STORE":"ledger","TERN_DB_STORE_DIR":str(PRIVATE)}
checks=0
OPEN='assert(db.open_store("ledger")==0)\n'
M1='CREATE TABLE entries(id INTEGER PRIMARY KEY, amount INTEGER NOT NULL)'
def check(ok,detail=""):
    global checks
    assert ok,detail
    checks+=1
def run(args,env=base,ok=True,timeout=90):
    r=subprocess.run([str(x) for x in args],env=env,capture_output=True,text=True,encoding="utf-8",errors="replace",timeout=timeout)
    check((r.returncode==0)==ok,(args[0],r.returncode,r.stdout,r.stderr))
    return r
def sha(path):return hashlib.sha256(path.read_bytes()).hexdigest()
def deny(exe,env):
    r=run([exe],env=env,ok=False)
    check(r.returncode==72 and "TERN-R0301" in r.stderr,r)
with tempfile.TemporaryDirectory(prefix="tern win store build ") as raw:
    p=pathlib.Path(raw)
    def build(name,body,manifest='database_store="ledger"',ok=True,http=False):
        f=p/"main.tern";f.write_text("use std.db\n"+("use std.http\n" if http else "")+body,encoding="utf-8")
        (p/"ternscript.toml").write_text("[permissions]\n"+manifest+"\n")
        exe=p/(name+".exe")
        run([CLI,"build",f,"-o",exe],ok=ok)
        return exe
    init=build("init",OPEN+'print(db.migrate(1,'+json.dumps(M1)+'))\nprint(db.bind2_int("INSERT INTO entries VALUES (?1,?2)",1,20))')
    check(run([init],env=env).stdout.strip().splitlines()==["1","1"])
    snapshot=PRIVATE/"ledger.terndb"
    check(snapshot.read_bytes().startswith(b"TERNDB1\0"))
    check(snapshot.stat().st_nlink==1)
    before=sha(snapshot)
    reader=build("read",OPEN+'print(db.version())\nprint(db.query("SELECT sum(amount) FROM entries"))')
    check(run([reader],env=env).stdout.strip().splitlines()==["1","20"])
    check(sha(snapshot)==before)
    idem=build("idem",OPEN+'print(db.migrate(1,'+json.dumps(M1)+'))')
    check(run([idem],env=env).stdout.strip()=="0")
    check(sha(snapshot)==before)
    bad=build("badmigrate",OPEN+'print(db.migrate(2,"CREATE TABLE partial(id INT); INSERT INTO absent VALUES(1)"))')
    deny(bad,env);check(sha(snapshot)==before)
    rollback=build("rollback",'''fn undo()->Int {
        db.exec("UPDATE entries SET amount=99")
        return 7
    }
    '''+OPEN+'print(db.transaction(undo))\nprint(db.query("SELECT sum(amount) FROM entries"))')
    check(run([rollback],env=env).stdout.strip().splitlines()==["7","20"])
    check(sha(snapshot)==before)
    commit=build("commit",'''fn apply()->Int {
        db.exec("UPDATE entries SET amount=25")
        return 0
    }
    '''+OPEN+'print(db.transaction(apply))')
    check(run([commit],env=env).stdout.strip()=="0")
    check(sha(snapshot)!=before)
    after=sha(snapshot)
    check(run([reader],env=env).stdout.strip().splitlines()==["1","25"])
    for k,v in [("TERN_ALLOW_DB_STORE","wrong"),("TERN_DB_STORE_DIR",str(p)),("TERN_DB_STORE_DIR",str(PRIVATE)+"\\..\\other")]:
        deny(reader,env|{k:v});check(sha(snapshot)==after)
    attach=build("unsafe",OPEN+'print(db.exec("ATTACH DATABASE \'outside.sqlite\' AS outside"))')
    deny(attach,env);check(not (PRIVATE/"outside.sqlite").exists() and sha(snapshot)==after)
    link=PRIVATE/"extra-snapshot";os.link(snapshot,link)
    try:deny(reader,env)
    finally:link.unlink()
    check(sha(snapshot)==after)
    raw=snapshot.read_bytes()
    snapshot.write_bytes(raw[:-1]+bytes([raw[-1]^1]))
    corrupt=sha(snapshot);deny(reader,env);check(sha(snapshot)==corrupt)
    snapshot.write_bytes(raw);check(sha(snapshot)==after)
    with socket.socket() as s:s.bind(("127.0.0.1",0));port=s.getsockname()[1]
    live_exe=build("server",OPEN+f'print(http.serve({port},"alive",10))',manifest=f'database_store="ledger"\nnetwork_listen=["127.0.0.1:{port}"]',http=True)
    log=p/"server.log"
    with log.open("w",encoding="utf-8") as output:
        live=subprocess.Popen([live_exe],env=env|{"TERN_ALLOW_LISTEN":f"127.0.0.1:{port}"},stdout=output,stderr=output)
        try:
            end=time.monotonic()+10
            while live.poll() is None and time.monotonic()<end and "listening" not in log.read_text(errors="replace"):time.sleep(.05)
            check(live.poll() is None and "listening" in log.read_text(errors="replace"),log.read_text(errors="replace"))
            deny(reader,env)
            try:
                PRIVATE.rename(PRIVATE.with_name(PRIVATE.name+"-moved"))
                raise AssertionError("pinned SQLite store directory unexpectedly moved")
            except OSError:check(True)
            h=http.client.HTTPConnection("127.0.0.1",port,timeout=5)
            h.request("GET","/health");r=h.getresponse();check(r.status==200 and r.read()==b"OK");h.close()
        finally:
            if live.poll() is None:live.kill();live.wait(timeout=5)
    # Abrupt process termination releases exclusive lock and preserves last commit.
    check(run([reader],env=env).stdout.strip().splitlines()==["1","25"])
    check(sha(snapshot)==after)
    check(sorted(x.name for x in PRIVATE.iterdir())==["ledger.lock","ledger.terndb"])
    print(f"PASS {checks} actual Windows NTFS SQLite durable store, rollback, restart, lock and integrity checks (not power-loss qualification)")
