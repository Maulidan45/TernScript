#!/usr/bin/env python3
"""Real isolated MySQL 8.4 native Linux TLS/caching_sha2_password checks.

Set TERN_MYSQL_TEST_BASE to the usr directory of a verified local Oracle
MySQL Community 8.4 Debian installation and TERN_OPENSSL to OpenSSL.
Pass the TernScript CLI as the first argument; optional TERN_MARIADB_LIB
can select the exact compiled archive. Run as a non-root user. No existing
server, network credential or system database is touched.
"""
import json, os, pathlib, socket, subprocess, sys, tempfile, time
def private_acl(path): pathlib.Path(path).chmod(0o600)

assert os.name == "posix" and os.getuid()!=0
CLI=pathlib.Path(sys.argv[1]).resolve()
BASE=pathlib.Path(os.environ["TERN_MYSQL_TEST_BASE"])
SERVER=BASE/"sbin/mysqld"
CLIENT=BASE/"bin/mysql"
OPENSSL=os.environ["TERN_OPENSSL"]
base={k:v for k,v in os.environ.items() if not k.upper().startswith(("MYSQL","MARIADB","TERN_MARIA_","TERN_ALLOW_MARIA"))}
checks=0
def check(ok,detail=""):
    global checks
    assert ok,detail
    checks+=1
def run(args,env=None,ok=True,timeout=90):
    p=subprocess.run([str(x) for x in args],env=env or base,capture_output=True,text=True,encoding="utf-8",errors="replace",timeout=timeout)
    check((p.returncode==0)==ok,(args[0],p.returncode,p.stdout,p.stderr))
    return p
def fail(exe,env):
    r=run([exe],env=env,ok=False)
    check(r.returncode==72 and "TERN-R0304" in r.stderr,r)
    check("synthetic-mysql" not in r.stderr,r.stderr)
with tempfile.TemporaryDirectory(prefix="tern isolated mysql ") as raw:
    p=pathlib.Path(raw);data=p/"data";proj=p/"src";proj.mkdir()
    PRIVATE=p/"private";PRIVATE.mkdir(mode=0o700)
    ca=PRIVATE/"ca.pem";leaf=PRIVATE/"leaf.pem";badleaf=PRIVATE/"badleaf.pem";cak=p/"ca.key";key=p/"server.key"
    run([OPENSSL,"req","-x509","-newkey","rsa:2048","-nodes","-days","1","-subj","/CN=TernMySQLFixtureCA","-addext","basicConstraints=critical,CA:TRUE","-keyout",cak,"-out",ca])
    def cert(host,cert,key,ip):
        csr=p/(host+".csr");ext=p/(host+".ext")
        ext.write_text("basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\nsubjectAltName=DNS:"+host+(",IP:127.0.0.1" if ip else "")+"\n")
        run([OPENSSL,"req","-new","-newkey","rsa:2048","-nodes","-subj",f"/CN={host}","-keyout",key,"-out",csr])
        run([OPENSSL,"x509","-req","-in",csr,"-CA",ca,"-CAkey",cak,"-CAcreateserial","-days","1","-extfile",ext,"-out",cert])
    cert("localhost",leaf,key,True);cert("wrong.invalid",badleaf,p/"bad.key",False)
    rp=PRIVATE/"reader";rp.write_bytes(b"synthetic-mysql-reader-91\n")
    wp=PRIVATE/"writer";wp.write_bytes(b"synthetic-mysql-writer-92\n")
    bad=PRIVATE/"bad";bad.write_bytes(b"synthetic-mysql-wrong\n")
    for x in (ca,leaf,badleaf,rp,wp,bad):private_acl(x)
    check("8.4." in run([SERVER,"--version"]).stdout and "MySQL" in run([SERVER,"--version"]).stdout)
    with socket.socket() as s:s.bind(("127.0.0.1",0));port=s.getsockname()[1]
    # Initialization is offline; no Windows service registration or existing DB.
    run([SERVER,"--no-defaults","--initialize-insecure",f"--basedir={BASE}",f"--lc-messages-dir={BASE}/share/mysql-8.4",f"--plugin-dir={BASE}/lib/mysql/plugin",f"--datadir={data}"],timeout=180)
    init=p/"init.sql"
    init.write_text("""ALTER USER 'root'@'localhost' IDENTIFIED WITH caching_sha2_password BY 'synthetic-mysql-root-93';
CREATE DATABASE ledger;
CREATE TABLE ledger.scores(value BIGINT NOT NULL);
INSERT INTO ledger.scores VALUES(18),(42);
CREATE USER 'tern_reader'@'127.0.0.1' IDENTIFIED WITH caching_sha2_password BY 'synthetic-mysql-reader-91' REQUIRE SSL;
CREATE USER 'tern_writer'@'127.0.0.1' IDENTIFIED WITH caching_sha2_password BY 'synthetic-mysql-writer-92' REQUIRE SSL;
CREATE USER 'tern_admin'@'127.0.0.1' IDENTIFIED WITH caching_sha2_password BY 'synthetic-mysql-admin-94' REQUIRE SSL;
GRANT SELECT ON ledger.scores TO 'tern_reader'@'127.0.0.1';
GRANT SELECT, INSERT, UPDATE, DELETE ON ledger.scores TO 'tern_writer'@'127.0.0.1';
GRANT SELECT ON ledger.scores TO 'tern_admin'@'127.0.0.1';
GRANT SHUTDOWN ON *.* TO 'tern_admin'@'127.0.0.1';
""")
    clientcfg=p/"client.ini"
    clientcfg.write_text(f'[client]\nuser=tern_admin\npassword=synthetic-mysql-admin-94\nhost=127.0.0.1\nport={port}\nprotocol=tcp\nssl-mode=VERIFY_IDENTITY\nssl-ca="{ca.as_posix()}"\n')
    def admin(sql):return run([CLIENT,f"--defaults-file={clientcfg}","--batch","--skip-column-names","ledger","-e",sql]).stdout.strip()
    log=p/"server.log"
    args=[SERVER,"--no-defaults",f"--basedir={BASE}",f"--lc-messages-dir={BASE}/share/mysql-8.4",f"--plugin-dir={BASE}/lib/mysql/plugin",f"--datadir={data}","--bind-address=127.0.0.1",f"--port={port}","--mysqlx=0","--secure-file-priv=NULL","--local-infile=0","--skip-name-resolve","--skip-log-bin","--innodb-buffer-pool-size=32M",f"--pid-file={p/'mysql.pid'}",f"--log-error={log}",f"--ssl-ca={ca}",f"--ssl-cert={leaf}",f"--ssl-key={key}","--require-secure-transport=ON","--tls-version=TLSv1.2,TLSv1.3",f"--init-file={init}","--socket="]
    proc=subprocess.Popen([str(x) for x in args],env=base,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    started=False
    try:
        end=time.monotonic()+45
        while proc.poll() is None and time.monotonic()<end:
            if log.exists() and "ready for connections" in log.read_text(errors="replace"):started=True;break
            time.sleep(.1)
        check(started,(proc.poll(),log.read_text(errors="replace") if log.exists() else "missing log"))
        check(admin("SELECT VERSION()").startswith("8.4."))
        env=base|{"TERN_ALLOW_MARIA":"ledger","TERN_MARIA_ENGINE":"mysql","TERN_MARIA_USER":"tern_reader","TERN_MARIA_PORT":str(port),"TERN_MARIA_PASSWORD_FILE":str(rp),"TERN_MARIA_CA_FILE":str(ca),"TERN_MARIA_CERT_FILE":str(leaf)}
        grant='[permissions]\ndatabase_mariadb="ledger"\n'
        def build(name,body,write=False,ok=True):
            src=proj/"main.tern";src.write_text('use std.db\ndb.maria_open("ledger")\n'+body+'\n')
            (proj/"ternscript.toml").write_text(grant+("database_mariadb_write=true\n" if write else ""))
            exe=proj/(name);run([CLI,"build",src,"-o",exe],ok=ok);return exe
        reader=build("read",'print(db.maria_query("SELECT count(*) FROM scores"))\nprint(db.maria_query_int("SELECT count(*) FROM scores WHERE value>?",20))\nprint(db.maria_query("SELECT @@session.max_execution_time"))')
        check(run([reader],env=env).stdout.strip().splitlines()==["2","1","2500"])
        for k,v in [("TERN_MARIA_ENGINE","mariadb"),("TERN_MARIA_ENGINE","unknown"),("TERN_ALLOW_MARIA","wrong"),("TERN_MARIA_PASSWORD_FILE",str(bad)),("TERN_MARIA_CERT_FILE",str(badleaf)),("MYSQL_HOST","elsewhere")]:
            fail(reader,env|{k:v})
        body='print(db.maria_bind_int("INSERT INTO scores VALUES(?)",7))\nprint(db.maria_query("SELECT CAST(SUM(value) AS SIGNED) FROM scores"))\nprint(db.maria_bind_int("DELETE FROM scores WHERE value=?",7))'
        build("manifestdeny",body,ok=False)
        writer=build("writer",body,write=True)
        wenv=env|{"TERN_MARIA_USER":"tern_writer","TERN_MARIA_PASSWORD_FILE":str(wp),"TERN_ALLOW_MARIA_WRITE":"ledger"}
        fail(writer,env|{"TERN_ALLOW_MARIA_WRITE":"ledger"})
        fail(writer,wenv|{"TERN_ALLOW_MARIA_WRITE":"wrong"})
        check(admin("SELECT count(*) FROM scores")=="2")
        check(run([writer],env=wenv).stdout.strip().splitlines()==["1","67","1"])
        check(admin("SELECT count(*) FROM scores")=="2")
        short=build("short",'print(db.maria_query("SELECT 1 + SLEEP(0.05)"))')
        check(run([short],env=env).stdout.strip()=="1")
        for i,query in enumerate(["SELECT NULL","SELECT 1; SELECT 2","SELECT 1 + SLEEP(5)","SELECT SLEEP(5)","SELECT 1,2"]):
            e=build("bad"+str(i),"print(db.maria_query("+json.dumps(query)+"))")
            start=time.monotonic();fail(e,env)
            if "SLEEP" in query:check(time.monotonic()-start<6)
        print(f"PASS {checks} real Linux MySQL 8.4 TLS/caching_sha2_password, grants, prepared operations and bounded query")
    finally:
        if started and proc.poll() is None:
            try:admin("SHUTDOWN");proc.wait(timeout=20)
            except (AssertionError,subprocess.TimeoutExpired):pass
        if proc.poll() is None:proc.terminate();proc.wait(timeout=10)
