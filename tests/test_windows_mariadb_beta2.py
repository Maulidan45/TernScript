#!/usr/bin/env python3
"""Actual isolated native Windows MariaDB 11.8.9 TLS integration."""
import json, os, pathlib, socket, subprocess, sys, tempfile, time
from private_windows_fixture import private_acl

assert os.name == "nt"
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(sys.argv[1]).resolve()
BASE=pathlib.Path(os.environ["TERN_MARIA_TEST_BASE"])
BIN=BASE/"bin"
PRIVATE=pathlib.Path(os.environ["TERN_MARIA_TEST_PRIVATE"])
DLL=pathlib.Path(os.environ["TERN_MARIA_TEST_DLL"])
OPENSSL=os.environ["TERN_OPENSSL"]
base={k:v for k,v in os.environ.items() if not k.upper().startswith(("MYSQL","MARIADB","TERN_MARIA_","TERN_ALLOW_MARIA"))}
checks=0

def check(ok,detail=""):
    global checks
    assert ok,detail
    checks+=1

def run(args,env=None,ok=True,timeout=45):
    p=subprocess.run([str(x) for x in args],env=env or base,capture_output=True,text=True,encoding="utf-8",errors="replace",timeout=timeout)
    check((p.returncode==0)==ok,(args[0],p.returncode,p.stdout,p.stderr))
    return p

def fail(exe,env):
    r=run([exe],env=env,ok=False)
    check(r.returncode==72 and "TERN-R0304" in r.stderr,r)
    check("synthetic-" not in r.stderr,r.stderr)

with tempfile.TemporaryDirectory(prefix="tern native maria ") as raw:
    p=pathlib.Path(raw); data=p/"data";project=p/"src";project.mkdir()
    ca=PRIVATE/"ca.pem";leaf=PRIVATE/"leaf.pem";badleaf=PRIVATE/"wrong-leaf.pem"
    key=p/"leaf.key";cak=p/"ca.key"
    run([OPENSSL,"req","-x509","-newkey","rsa:2048","-nodes","-days","1","-subj","/CN=TernMariaFixtureCA","-addext","basicConstraints=critical,CA:TRUE","-keyout",cak,"-out",ca])
    def cert(host,cert,key,ip):
        csr=p/(host+".csr");ext=p/(host+".ext")
        ext.write_text("basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\nsubjectAltName=DNS:"+host+(",IP:127.0.0.1" if ip else "")+"\n")
        run([OPENSSL,"req","-new","-newkey","rsa:2048","-nodes","-subj",f"/CN={host}","-keyout",key,"-out",csr])
        run([OPENSSL,"x509","-req","-in",csr,"-CA",ca,"-CAkey",cak,"-CAcreateserial","-days","1","-extfile",ext,"-out",cert])
    cert("localhost",leaf,key,True);cert("wrong.invalid",badleaf,p/"wrong.key",False)
    pw=PRIVATE/"password";pw.write_bytes(b"synthetic-app-test-91\n")
    bpw=PRIVATE/"bad-password";bpw.write_bytes(b"synthetic-wrong-test-91\n")
    wpw=PRIVATE/"writer-password";wpw.write_bytes(b"synthetic-writer-test-94\n")
    for x in (ca,leaf,badleaf,pw,bpw,wpw,*DLL.parent.glob("*.dll")):private_acl(x)
    with socket.socket() as s:
        s.bind(("127.0.0.1",0));port=s.getsockname()[1]
    check("11.8.9" in run([BIN/"mariadbd.exe","--version"]).stdout)
    # No Windows service creation; data is temporary and only loopback is bound.
    run([BIN/"mariadb-install-db.exe",f"--datadir={data}",f"--port={port}","--password=synthetic-root-test-93"],timeout=120)
    init=p/"init.sql"
    init.write_text("""CREATE DATABASE ledger;
CREATE TABLE ledger.scores(value BIGINT NOT NULL);
INSERT INTO ledger.scores VALUES (18),(42);
CREATE USER 'tern_app'@'127.0.0.1' IDENTIFIED BY 'synthetic-app-test-91' REQUIRE SSL;
GRANT SELECT ON ledger.scores TO 'tern_app'@'127.0.0.1';
CREATE USER 'tern_writer'@'127.0.0.1' IDENTIFIED BY 'synthetic-writer-test-94' REQUIRE SSL;
GRANT SELECT, INSERT, UPDATE, DELETE ON ledger.scores TO 'tern_writer'@'127.0.0.1';
CREATE USER 'tern_admin'@'127.0.0.1' IDENTIFIED BY 'synthetic-admin-test-92' REQUIRE SSL;
GRANT ALL ON ledger.* TO 'tern_admin'@'127.0.0.1';
GRANT SHUTDOWN ON *.* TO 'tern_admin'@'127.0.0.1';
""")
    cnf=p/"client.ini";cnf.write_text(f"[client]\nuser=tern_admin\npassword=synthetic-admin-test-92\nhost=127.0.0.1\nport={port}\nprotocol=tcp\nssl-ca=\"{ca.as_posix()}\"\nssl-verify-server-cert\n")
    def admin(sql):return run([BIN/"mariadb.exe",f"--defaults-file={cnf}","--batch","--skip-column-names","ledger","-e",sql]).stdout.strip()
    log=p/"server.log"
    args=[BIN/"mariadbd.exe","--no-defaults",f"--basedir={BASE}",f"--datadir={data}","--bind-address=127.0.0.1",f"--port={port}",f"--pid-file={p/'server.pid'}",f"--log-error={log}","--skip-name-resolve","--innodb-buffer-pool-size=32M","--skip-log-bin",f"--ssl-ca={ca}",f"--ssl-cert={leaf}",f"--ssl-key={key}","--require-secure-transport=ON",f"--init-file={init}"]
    proc=subprocess.Popen([str(x) for x in args],env=base,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    started=False
    try:
        end=time.monotonic()+30
        while proc.poll() is None and time.monotonic()<end:
            if log.exists() and "ready for connections" in log.read_text(errors="replace"):
                started=True;break
            time.sleep(.1)
        check(started,(proc.poll(),log.read_text(errors="replace") if log.exists() else "missing log"))
        env=base|{"TERN_ALLOW_MARIA":"ledger","TERN_MARIA_USER":"tern_app","TERN_MARIA_PORT":str(port),"TERN_MARIA_PASSWORD_FILE":str(pw),"TERN_MARIA_CA_FILE":str(ca),"TERN_MARIA_CERT_FILE":str(leaf),"TERN_MARIA_DLL":str(DLL)}
        grant='[permissions]\ndatabase_mariadb="ledger"\n'
        def build(name,body,write=False,ok=True):
            source=project/"main.tern";source.write_text('use std.db\ndb.maria_open("ledger")\n'+body+'\n',encoding="utf-8")
            (project/"ternscript.toml").write_text(grant+("database_mariadb_write=true\n" if write else ""),encoding="utf-8")
            exe=project/(name+".exe")
            run([CLI,"build",source,"-o",exe],ok=ok,timeout=90)
            return exe
        reader=build("read",'print(db.maria_query("SELECT count(*) FROM scores"))\nprint(db.maria_query_int("SELECT count(*) FROM scores WHERE value>?",20))')
        check(run([reader],env=env).stdout.strip().splitlines()==["2","1"])
        ssl=build("ssl",'print(db.maria_query("SELECT IF((SELECT VARIABLE_VALUE FROM information_schema.SESSION_STATUS WHERE VARIABLE_NAME=\'SSL_CIPHER\')<>\'\',1,0)"))')
        check(run([ssl],env=env).stdout.strip()=="1")
        for key,val in [("TERN_ALLOW_MARIA","wrong"),("TERN_MARIA_PASSWORD_FILE",str(bpw)),("TERN_MARIA_CERT_FILE",str(badleaf)),("TERN_MARIA_DLL",str(p/"libmariadb.dll")),("mysql_host","elsewhere"),("TERN_MARIA_PORT","0")]:
            fail(reader,env|{key:val})
        alias=PRIVATE/"password-link";os.link(pw,alias)
        try:fail(reader,env)
        finally:alias.unlink()
        for i,query in enumerate(["SELECT NULL","SELECT 1; SELECT 2","SELECT SLEEP(5)","SELECT 1,2","DELETE FROM scores RETURNING value"]):
            exe=build("denied"+str(i),"print(db.maria_query("+json.dumps(query)+"))")
            before=time.monotonic();fail(exe,env)
            if "SLEEP" in query:check(time.monotonic()-before<6)
        body='print(db.maria_bind_int("INSERT INTO scores VALUES(?)",7))\nprint(db.maria_query("SELECT CAST(SUM(value) AS SIGNED) FROM scores"))\nprint(db.maria_bind_int("DELETE FROM scores WHERE value=?",7))'
        build("manifestdeny",body,ok=False)
        writer=build("writer",body,write=True)
        wenv=env|{"TERN_MARIA_USER":"tern_writer","TERN_MARIA_PASSWORD_FILE":str(wpw),"TERN_ALLOW_MARIA_WRITE":"ledger"}
        fail(writer,env|{"TERN_ALLOW_MARIA_WRITE":"ledger"})
        fail(writer,wenv|{"TERN_ALLOW_MARIA_WRITE":"wrong"})
        check(admin("SELECT count(*) FROM scores")=="2")
        check(run([writer],env=wenv).stdout.strip().splitlines()==["1","67","1"])
        check(admin("SELECT count(*) FROM scores")=="2")
        print(f"PASS {checks} actual Windows MariaDB 11.8.9 TLS, prepared scalar queries, grant denials and I/O bounds checks")
    finally:
        if started and proc.poll() is None:
            try:admin("SHUTDOWN");proc.wait(timeout=15)
            except (AssertionError, subprocess.TimeoutExpired):pass
        if proc.poll() is None:proc.terminate();proc.wait(timeout=10)
