#!/usr/bin/env python3
"""Actual isolated MariaDB 11.8.9 TLS server and Connector/C 3.4.10 native tests."""
import contextlib,json,os,pathlib,socket,subprocess,tempfile,threading,time
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
BASE=pathlib.Path(os.environ.get("TERN_MARIA_TEST_BASE",ROOT.parent/".tern-mariadb/root/usr")).resolve()
SERVER=BASE/"sbin/mariadbd";CLIENT=BASE/"bin/mariadb";INSTALL=BASE/"bin/mariadb-install-db"
if not all(x.is_file() for x in (SERVER,CLIENT,INSTALL)):raise SystemExit("Set TERN_MARIA_TEST_BASE to verified local MariaDB rootless usr directory")
if os.getuid()==0:raise SystemExit("Run test as non-root")
baseenv={k:v for k,v in os.environ.items() if not k.startswith(("MYSQL","MARIADB","TERN_ALLOW_MARIA","TERN_MARIA_"))}
grant='[permissions]\ndatabase_mariadb="ledger"\n'
write_grant=grant+'database_mariadb_write=true\n'
example=(ROOT/"examples/mariadb/main.tern").read_text()
checks=0
def check(ok,detail=""):
    global checks
    assert ok,detail
    checks+=1
def run(args,env=baseenv,timeout=20):
    return subprocess.run(list(map(str,args)),env=env,text=True,capture_output=True,timeout=timeout)
def must(args,env=baseenv,timeout=20):
    r=run(args,env,timeout);assert r.returncode==0,(args[0],r.stdout,r.stderr)
    return r.stdout
def private(path,data):
    path.write_text(data);path.chmod(0o600);return path
def port():
    with socket.socket() as s:
        s.bind(("127.0.0.1",0));return s.getsockname()[1]
def certs(p):
    ca=p/"ca.pem";cak=p/"ca.key"
    must(["openssl","req","-x509","-newkey","ec","-pkeyopt","ec_paramgen_curve:prime256v1","-nodes","-days","1","-subj","/CN=TernMariaTestCA","-addext","basicConstraints=critical,CA:TRUE","-keyout",cak,"-out",ca])
    def leaf(host):
        key=p/(host+".key");csr=p/(host+".csr");cert=p/(host+".pem")
        ext=private(p/(host+".ext"),f"basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature\nextendedKeyUsage=serverAuth\nsubjectAltName=DNS:{host}"+(",IP:127.0.0.1" if host=="localhost" else "")+"\n")
        must(["openssl","req","-new","-newkey","ec","-pkeyopt","ec_paramgen_curve:prime256v1","-nodes","-subj",f"/CN={host}","-keyout",key,"-out",csr])
        must(["openssl","x509","-req","-in",csr,"-CA",ca,"-CAkey",cak,"-CAcreateserial","-days","1","-extfile",ext,"-out",cert])
        cert.chmod(0o600);key.chmod(0o600);return cert,key
    ca.chmod(0o600);cak.chmod(0o600);return ca,leaf("localhost"),leaf("wrong.invalid")
def src(sql):return 'use std.db\ndb.maria_open("ledger")\nprint(db.maria_query('+json.dumps(sql)+'))\n'
def fails(r):
    check(r.returncode==72 and "TERN-R0304" in r.stderr,(r.returncode,r.stdout,r.stderr))
    check("synthetic-" not in r.stderr and str(p) not in r.stderr,r.stderr)
def deny(r):check(r.returncode!=0 and "TERN-E" in r.stderr,(r.returncode,r.stderr))
with tempfile.TemporaryDirectory(prefix="ternmaria.",dir=ROOT.parent) as d:
    p=pathlib.Path(d);proj=p/"project";proj.mkdir()
    for name in ("data","tmp","home"):(p/name).mkdir()
    serverenv=baseenv|{"LD_LIBRARY_PATH":str(BASE/"lib/x86_64-linux-gnu"),"TMPDIR":str(p/"tmp"),"HOME":str(p/"home")}
    r=run([INSTALL,"--no-defaults",f"--basedir={BASE}",f"--datadir={p/'data'}","--skip-test-db","--auth-root-authentication-method=normal","--force","--skip-name-resolve","--innodb-use-native-aio=0","--innodb-buffer-pool-size=32M","--innodb-log-file-size=8M"],serverenv,60)
    check(r.returncode==0,(r.stdout,r.stderr))
    ca,leaf,wrong_leaf=certs(p)
    other_ca=p/"other-ca.pem";other_key=p/"other-ca.key"
    must(["openssl","req","-x509","-newkey","ec","-pkeyopt","ec_paramgen_curve:prime256v1","-nodes","-days","1","-subj","/CN=OtherTestCA","-addext","basicConstraints=critical,CA:TRUE","-keyout",other_key,"-out",other_ca])
    other_ca.chmod(0o600);other_key.chmod(0o600)
    pw=private(p/"password","synthetic-app-test-91\n");badpw=private(p/"bad-password","synthetic-wrong-test-91\n")
    writerpw=private(p/"writer-password","synthetic-writer-test-94\n")
    init=private(p/"init.sql","""ALTER USER 'root'@'localhost' IDENTIFIED BY 'synthetic-root-test-93';
CREATE DATABASE ledger;
CREATE TABLE ledger.scores(value BIGINT NOT NULL);
INSERT INTO ledger.scores VALUES (18),(42);
CREATE USER 'tern_app'@'127.0.0.1' IDENTIFIED BY 'synthetic-app-test-91' REQUIRE SSL;
GRANT SELECT ON ledger.scores TO 'tern_app'@'127.0.0.1';
CREATE USER 'tern_writer'@'127.0.0.1' IDENTIFIED BY 'synthetic-writer-test-94' REQUIRE SSL;
GRANT SELECT, INSERT, UPDATE, DELETE ON ledger.scores TO 'tern_writer'@'127.0.0.1';
CREATE USER 'tern_admin'@'127.0.0.1' IDENTIFIED BY 'synthetic-admin-test-92' REQUIRE SSL;
GRANT ALL ON ledger.* TO 'tern_admin'@'127.0.0.1';
""")
    listen=port()
    env=baseenv|{"TERN_ALLOW_MARIA":"ledger","TERN_MARIA_PORT":str(listen),"TERN_MARIA_USER":"tern_app","TERN_MARIA_PASSWORD_FILE":str(pw),"TERN_MARIA_CA_FILE":str(ca),"TERN_MARIA_CERT_FILE":str(leaf[0])}
    writer=env|{"TERN_MARIA_USER":"tern_writer","TERN_MARIA_PASSWORD_FILE":str(writerpw),"TERN_ALLOW_MARIA_WRITE":"ledger"}
    cnf=private(p/"client.cnf",f"[client]\nuser=tern_admin\npassword=synthetic-admin-test-92\nhost=127.0.0.1\nport={listen}\nprotocol=tcp\nssl-ca={ca}\nssl-verify-server-cert\n")
    def admin(sql):
        return must([CLIENT,f"--defaults-file={cnf}","--batch","--skip-column-names","ledger","-e",sql],serverenv)
    def test(code,manifest=grant,e=env,action="run",extra=()):
        f=proj/"main.tern";f.write_text(code);(proj/"ternscript.toml").write_text(manifest)
        return run([CLI,action,f,*extra],e,25)
    @contextlib.contextmanager
    def server(pair,initial=False):
        cert,key=pair;log=p/"server.log"
        if log.exists():log.unlink()
        args=[SERVER,"--no-defaults",f"--basedir={BASE}",f"--datadir={p/'data'}","--bind-address=127.0.0.1",f"--port={listen}","--socket=",f"--pid-file={p/'server.pid'}",f"--log-error={log}","--skip-name-resolve","--innodb-use-native-aio=0","--innodb-buffer-pool-size=32M","--innodb-log-file-size=8M","--skip-log-bin",f"--ssl-ca={ca}",f"--ssl-cert={cert}",f"--ssl-key={key}","--require-secure-transport=ON"]
        if initial:args.append(f"--init-file={init}")
        proc=subprocess.Popen(list(map(str,args)),env=serverenv,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        try:
            end=time.monotonic()+10
            while True:
                if proc.poll() is not None:raise RuntimeError(log.read_text())
                if log.is_file() and "ready for connections" in log.read_text():break
                if time.monotonic()>=end:raise RuntimeError(log.read_text())
                time.sleep(.08)
            yield
        finally:
            proc.terminate()
            try:proc.wait(timeout=10)
            except subprocess.TimeoutExpired:proc.kill();proc.wait()
    with server(leaf,True):
        check(admin("SELECT VERSION()").startswith("11.8.9"))
        check("TLS_" in admin("SHOW SESSION STATUS LIKE 'Ssl_cipher'"))
        r=test(example);check(r.returncode==0 and r.stdout=="60\n2\n",r)
        for sql,want in [("SELECT 42","42\n"),("SELECT CAST(-9223372036854775808 AS SIGNED)","-9223372036854775808\n"),("SELECT CAST(9223372036854775807 AS SIGNED)","9223372036854775807\n")]:
            r=test(src(sql));check(r.returncode==0 and r.stdout==want,r)
        for sql in ["SELECT 1 WHERE false","SELECT NULL","SELECT 1,2","SELECT 1 UNION ALL SELECT 2","SELECT '42'","SELECT 42.0","SELECT SUM(value) FROM scores","SELECT CAST(9223372036854775808 AS UNSIGNED)","SELECT 1; SELECT 2","SELECT REPEAT('1',100000)","SELECT 1/0","DELETE FROM scores","CREATE TABLE forbidden(x int)","SELECT CAST(SLEEP(5) AS SIGNED)"]:
            before=time.monotonic();fails(test(src(sql)))
            if "SLEEP" in sql:check(time.monotonic()-before<6)
        check(admin("SELECT COUNT(*) FROM scores")=="2\n")
        # Actual binary prepared parameter and strict scalar result semantics.
        open_='use std.db\ndb.maria_open("ledger")\n'
        def op(name,sql,param=None):
            return open_+"print(db."+name+"("+json.dumps(sql)+("" if param is None else ","+str(param))+"))\n"
        for sql,param,want in [
            ("SELECT value FROM scores WHERE value = ?",18,"18\n"),
            ("SELECT CAST(? AS SIGNED)","-9223372036854775807 - 1","-9223372036854775808\n"),
            ("SELECT CAST(? AS SIGNED)",9223372036854775807,"9223372036854775807\n"),
            ("SELECT CAST(? AS UNSIGNED)",42,"42\n"),
        ]:
            r=test(op("maria_query_int",sql,param));check(r.returncode==0 and r.stdout==want,r)
        for sql,param in [
            ("SELECT 42",1),("SELECT ?+?",1),("SELECT ? WHERE FALSE",1),
            ("SELECT value FROM scores WHERE value > ?",0),
            ("SELECT CAST(? AS CHAR)",42),("SELECT CAST(? AS UNSIGNED)",-1),
            ("SELECT ?; SELECT 2",1),("SELECT ? / 0",1),
        ]:fails(test(op("maria_query_int",sql,param)))
        for code in [op("maria_bind_int","INSERT INTO scores VALUES (?)",23),
                     op("maria_exec","DELETE FROM scores WHERE value=18")]:
            deny(test(code,e=writer,action="check"))
            for bad in [{k:v for k,v in writer.items() if k!="TERN_ALLOW_MARIA_WRITE"},
                        writer|{"TERN_ALLOW_MARIA_WRITE":"other"},
                        env|{"TERN_ALLOW_MARIA_WRITE":"ledger"}]:
                fails(test(code,write_grant,e=bad))
            check(admin("SELECT COUNT(*) FROM scores")=="2\n")
        # The scalar API must reject command shape *before* execution, even
        # with a valid writer account and no application write grant.
        for sql in ["DELETE FROM scores WHERE value=18","INSERT INTO scores VALUES (99)"]:
            fails(test(op("maria_query",sql),e=writer))
        fails(test(op("maria_query_int","DELETE FROM scores WHERE value=?",18),e=writer))
        # MariaDB supports result-bearing DML. A field-count check alone
        # cannot protect the runtime's write grant from ... RETURNING.
        for sql in ["INSERT INTO scores VALUES (99) RETURNING value",
                    "DELETE FROM scores WHERE value=18 RETURNING value",
                    "REPLACE INTO scores VALUES (99) RETURNING value",
                    "/* read? */ INSERT INTO scores VALUES (99) RETURNING value"]:
            fails(test(op("maria_query",sql),e=writer))
        fails(test(op("maria_query_int","INSERT INTO scores VALUES (?) RETURNING value",99),e=writer))
        # Ordinary case/whitespace variations still accepted.
        r=test(op("maria_query","  sElEcT 42"),e=writer);check(r.returncode==0 and r.stdout=="42\n",r)
        check(admin("SELECT COUNT(*) FROM scores")=="2\n")
        r=test(op("maria_bind_int","INSERT INTO scores VALUES (?)",23),write_grant,e=writer);check(r.returncode==0 and r.stdout=="1\n",r)
        r=test(op("maria_bind_int","UPDATE scores SET value=value+1 WHERE value=?",23),write_grant,e=writer);check(r.returncode==0 and r.stdout=="1\n",r)
        r=test(op("maria_bind_int","DELETE FROM scores WHERE value=?",24),write_grant,e=writer);check(r.returncode==0 and r.stdout=="1\n",r)
        check(admin("SELECT COUNT(*) FROM scores")=="2\n")
        def txn(end):return open_+'print(db.maria_exec("START TRANSACTION"))\nprint(db.maria_bind_int("INSERT INTO scores VALUES (?)",31))\n'+end
        r=test(txn('print(db.maria_exec("ROLLBACK"))\n'),write_grant,e=writer);check(r.returncode==0 and r.stdout=="0\n1\n0\n",r)
        check(admin("SELECT COUNT(*) FROM scores")=="2\n")
        r=test(txn('print(db.maria_exec("COMMIT"))\n'),write_grant,e=writer);check(r.returncode==0 and r.stdout=="0\n1\n0\n",r)
        check(admin("SELECT COUNT(*) FROM scores")=="3\n")
        admin("DELETE FROM scores WHERE value=31")
        r=test((ROOT/"examples/mariadb_write/main.tern").read_text(),write_grant,e=writer)
        check(r.returncode==0 and r.stdout=="1\n31\n",r)
        check(admin("SELECT COUNT(*) FROM scores")=="2\n")
        fails(test(txn('print(db.maria_bind_int("INSERT INTO nonexistent VALUES (?)",1))\n'),write_grant,e=writer))
        check(admin("SELECT COUNT(*) FROM scores")=="2\n")
        for name,sql,param in [
            ("maria_exec","SELECT 1",None),("maria_exec","DELETE FROM scores; SELECT 1",None),
            ("maria_bind_int","DELETE FROM scores",1),("maria_bind_int","DELETE FROM scores WHERE value=? OR value=?",1),
            ("maria_exec","CREATE TABLE forbidden(x int)",None),
        ]:fails(test(op(name,sql,param),write_grant,e=writer))
        check(admin("SELECT COUNT(*) FROM scores")=="2\n")
        for code in [open_+'let sql="SELECT ?"\nprint(db.maria_query_int(sql,1))',
                     open_+'print(db.maria_query_int("SELECT ?",true))',
                     open_+'print(db.maria_bind_int("INSERT INTO scores VALUES (?)",1))']:
            deny(test(code,grant,action="check"))
        r=test(op("maria_bind_int","INSERT INTO scores VALUES (?)",23),write_grant,action="context")
        check(r.returncode==0 and "database.mariadb.write" in json.loads(r.stdout)["effects"]["required"],r)
        for k,v in [("TERN_ALLOW_MARIA","other"),("TERN_MARIA_PORT","05432"),("TERN_MARIA_PORT","0"),("TERN_MARIA_USER","root"),("TERN_MARIA_USER","user bad"),("TERN_MARIA_PASSWORD_FILE",str(badpw)),("TERN_MARIA_CA_FILE",str(other_ca)),("MYSQL_PWD","synthetic-other"),("MARIADB_HOST","other")]:
            fails(test(example,e=env|{k:v}))
        for k in ["TERN_ALLOW_MARIA","TERN_MARIA_PORT","TERN_MARIA_USER","TERN_MARIA_PASSWORD_FILE","TERN_MARIA_CA_FILE","TERN_MARIA_CERT_FILE"]:
            fails(test(example,e={a:b for a,b in env.items() if a!=k}))
        link=p/"link";link.symlink_to(pw);fails(test(example,e=env|{"TERN_MARIA_PASSWORD_FILE":str(link)}));link.unlink()
        os.link(pw,link);fails(test(example));link.unlink()
        pw.chmod(0o644);fails(test(example));pw.chmod(0o600)
        ca.chmod(0o644);fails(test(example));ca.chmod(0o600)
        p.chmod(0o755);fails(test(example));p.chmod(0o700)
        for m in ["","[permissions]\ndatabase_memory=true\n","[permissions]\ndatabase_postgres=\"ledger\"\n","[permissions]\ndatabase_mariadb=\"other\"\n","[permissions]\ndatabase_mariadb=\"../ledger\"\n"]:
            deny(test(example,m,action="check"))
        for code in ['use std.db\nlet name="ledger"\ndb.maria_open(name)','use std.db\ndb.maria_open("ledger")\nlet sql="SELECT 1"\ndb.maria_query(sql)','use std.db\ndb.maria_query("SELECT 1")',example+'\nprint(db.query("SELECT 1"))',example+'\ndb.pg_open("ledger")',example+'\ndb.redis_open("ledger")','use std.http\n'+example+'\nprint(http.serve(8888,"x",1))','use std.text\n'+example+'\nlet t=text.new("x")']:
            deny(test(code,grant+'database_memory=true\ndatabase_postgres="ledger"\ndatabase_redis="ledger"\nnetwork_listen=["127.0.0.1:8888"]\n',action="check"))
        deny(test(example,action="check",extra=("--target","wasm")))
        fails(test('use std.db\nprint(db.maria_query("SELECT 1"))\ndb.maria_open("ledger")'))
        fails(test('use std.db\ndb.maria_open("ledger")\ndb.maria_open("ledger")'))
        r=test(example,action="context");check(r.returncode==0,r)
        c=json.loads(r.stdout)["effects"];check("database.mariadb" in c["required"] and c["database_mariadb"]==["ledger"])
        app=p/"app";r=test(example,action="build",extra=("--profile","size","-o",str(app)));check(r.returncode==0,r)
        r=run([app],env);check(r.returncode==0 and r.stdout=="60\n2\n",r)
        check("libmariadb" not in must(["ldd",app]))
        check(b"synthetic-app-test" not in app.read_bytes())
        size=app.stat().st_size
    with server(wrong_leaf):
        fails(test(example))
        fails(test(example,e=env|{"TERN_MARIA_CERT_FILE":str(wrong_leaf[0])}))
    # A socket that never presents a greeting must not extend the connect deadline.
    listen2=port();ready=threading.Event();errors=[]
    def stall():
        try:
            with socket.socket() as s:
                s.bind(("127.0.0.1",listen2));s.listen();s.settimeout(5);ready.set()
                c,_=s.accept()
                with c:time.sleep(3.5)
        except Exception as e:errors.append(repr(e));ready.set()
    th=threading.Thread(target=stall);th.start();assert ready.wait(3)
    before=time.monotonic();r=run([app],env|{"TERN_MARIA_PORT":str(listen2)},timeout=7)
    fails(r);check(time.monotonic()-before<5);th.join(6);check(not th.is_alive() and not errors,errors)
print(f"MariaDB: {checks} actual TLS, prepared query/command, transaction, grant, privilege and deadline checks passed; native application {size} bytes.")
