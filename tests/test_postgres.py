#!/usr/bin/env python3
"""Real rootless PostgreSQL TLS integration; synthetic local data only."""
import os, pathlib, socket, subprocess, tempfile, time, json, pwd
ROOT = pathlib.Path(__file__).resolve().parents[1]
CLI = pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
BIN = pathlib.Path(os.environ.get("TERN_PG_BIN",ROOT.parent/".tern-postgres/root/usr/lib/postgresql/17/bin"))
SHARE = pathlib.Path(os.environ.get("TERN_PG_SHARE",ROOT.parent/".tern-postgres/root/usr/share/postgresql/17"))
if not (BIN/"initdb").exists() or not SHARE.is_dir():
    raise SystemExit("Set TERN_PG_BIN and TERN_PG_SHARE to a local PostgreSQL 17 installation (non-root)")
if os.getuid()==0:
    raise SystemExit("Run as non-root; test creates only an ephemeral local database")
checks=0
def check(ok, detail=""):
    global checks
    assert ok, detail
    checks+=1
def cmd(args,env=None,timeout=20):
    return subprocess.run(list(map(str,args)),env=env,text=True,capture_output=True,timeout=timeout)
def must(args,env=None,timeout=20):
    r=cmd(args,env,timeout)
    assert r.returncode==0,(args[0],r.stdout,r.stderr)
    return r.stdout
def src(sql):
    return 'use std.db\ndb.pg_open("ledger")\nprint(db.pg_query('+json.dumps(sql)+'))\n'
def test_src(code,manifest,env,action="run",extra=()):
    source=proj/"main.tern"
    source.write_text(code)
    (proj/"ternscript.toml").write_text(manifest)
    return cmd([CLI,action,source,*extra],env,25)
def fails(r,code=72):
    check(r.returncode==code and "TERN-R0302" in r.stderr,(r.returncode,r.stdout,r.stderr))
def denied(r):
    check(r.returncode!=0 and "TERN-E" in r.stderr,(r.returncode,r.stdout,r.stderr))
baseenv={k:v for k,v in os.environ.items() if not k.startswith("PG") and not k.startswith("TERN_ALLOW_PG") and not k.startswith("TERN_PG_")}
baseenv["LC_ALL"]="C"
grant='[permissions]\ndatabase_postgres="ledger"\n'
with tempfile.TemporaryDirectory(prefix="ternpg.") as d:
    p=pathlib.Path(d)
    proj=p/"project";proj.mkdir()
    password=p/"password";password.write_text("synthetic-test-only-Password73\n");password.chmod(0o600)
    app_password=p/"app-password";app_password.write_text("synthetic-app-only-Password91\n");app_password.chmod(0o600)
    wrong_password=p/"wrong-password";wrong_password.write_text("incorrect-synthetic\n");wrong_password.chmod(0o600)
    cert=p/"certificate.pem";key=p/"key.pem"
    wrong_cert=p/"wrong-cert.pem";wrong_key=p/"wrong-key.pem"
    def make_cert(cert,key,host):
        must(["openssl","req","-x509","-newkey","ec","-pkeyopt","ec_paramgen_curve:prime256v1","-nodes","-days","1","-subj",f"/CN={host}","-addext",f"subjectAltName=DNS:{host}","-keyout",key,"-out",cert])
        cert.chmod(0o600);key.chmod(0o600)
    make_cert(cert,key,"localhost")
    make_cert(wrong_cert,wrong_key,"other.invalid")
    with socket.socket() as s:
        s.bind(("127.0.0.1",0));port=s.getsockname()[1]
    admin=pwd.getpwuid(os.getuid()).pw_name
    must([BIN/"initdb","-D",p/"data","-L",SHARE,"--auth-host=scram-sha-256","--auth-local=peer",f"--username={admin}",f"--pwfile={password}","--no-locale","--encoding=UTF8"],baseenv,60)
    (p/"data/pg_hba.conf").write_text("hostssl all all 127.0.0.1/32 scram-sha-256\nhostnossl all all 127.0.0.1/32 reject\n")
    started=False
    try:
        must([BIN/"pg_ctl","-D",p/"data","-l",p/"server.log","-o",f"-h 127.0.0.1 -k '' -p {port} -c ssl=on -c ssl_cert_file={cert} -c ssl_key_file={key}","-w","-t","10","start"],baseenv,20)
        started=True
        adminenv=baseenv|{"PGPASSWORD":password.read_text().strip()}
        def psql(db,query):
            return must([BIN/"psql","-X",f"host=localhost hostaddr=127.0.0.1 port={port} dbname={db} user={admin} sslmode=verify-full sslrootcert={cert}","-v","ON_ERROR_STOP=1","-At","-c",query],adminenv)
        psql("postgres","CREATE ROLE tern_app LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION PASSWORD 'synthetic-app-only-Password91'")
        psql("postgres","CREATE DATABASE ledger")
        psql("ledger","REVOKE CREATE ON SCHEMA public FROM PUBLIC; CREATE TABLE scores(value bigint); INSERT INTO scores VALUES (18),(42); GRANT SELECT ON scores TO tern_app")
        check(psql("ledger","select current_setting('server_version')").startswith("17."))
        env=baseenv|{"TERN_ALLOW_PG":"ledger","TERN_PG_PORT":str(port),"TERN_PG_USER":"tern_app","TERN_PG_PASSWORD_FILE":str(app_password),"TERN_PG_CA_FILE":str(cert)}
        example=(ROOT/"examples/postgres/main.tern").read_text()
        r=test_src(example,grant,env);check(r.returncode==0 and r.stdout=="2\n1\n",r)
        r=test_src(src("SELECT CASE WHEN (SELECT ssl FROM pg_stat_ssl WHERE pid=pg_backend_pid()) THEN 1 ELSE 0 END"),grant,env)
        check(r.returncode==0 and r.stdout=="1\n",r)
        r=test_src('use std.db\ndb.pg_open("ledger")\nprint(db.pg_query_int("SELECT $1::bigint", -9223372036854775807 - 1))\nprint(db.pg_query("SELECT 9223372036854775807::bigint"))',grant,env)
        check(r.returncode==0 and r.stdout=="-9223372036854775808\n9223372036854775807\n",r)
        for sql in ["SELECT 1::smallint","SELECT 42::int","SELECT 42::bigint"]:
            r=test_src(src(sql),grant,env);check(r.returncode==0,r)
        for sql in ["SELECT 1 WHERE false","SELECT NULL::bigint","SELECT 1,2","SELECT 1 UNION ALL SELECT 2","SELECT '42'::text","SELECT 42.0","SELECT 1; SELECT 2","SELECT 1 FROM pg_sleep(5)","SELECT 1/0","DELETE FROM scores RETURNING value","SELECT 1; DROP TABLE scores","CREATE TABLE forbidden(x int)"]:
            before=time.monotonic();r=test_src(src(sql),grant,env);fails(r)
            if "pg_sleep" in sql:check(time.monotonic()-before<6,"deadline not bounded")
            check("synthetic-app-only" not in r.stderr and str(p) not in r.stderr,r.stderr)
        check(psql("ledger","select count(*) from scores")=="2\n")
        fails(test_src('use std.db\nprint(db.pg_query("SELECT 1"))\ndb.pg_open("ledger")',grant,env))
        fails(test_src('use std.db\ndb.pg_open("ledger")\ndb.pg_open("ledger")',grant,env))
        for keyname,value in [("TERN_ALLOW_PG","other"),("TERN_PG_PORT","05432"),("TERN_PG_PORT","0"),("TERN_PG_USER","tern_app host=elsewhere"),("TERN_PG_PASSWORD_FILE",str(wrong_password)),("TERN_PG_CA_FILE",str(wrong_cert)),("PGHOST","elsewhere"),("PGSERVICE","unexpected"),("PGOPTIONS","-c statement_timeout=0")]:
            fails(test_src(example,grant,env|{keyname:value}))
        for k in ["TERN_ALLOW_PG","TERN_PG_PORT","TERN_PG_USER","TERN_PG_PASSWORD_FILE","TERN_PG_CA_FILE"]:
            fails(test_src(example,grant,{a:b for a,b in env.items() if a!=k}))
        link=p/"link";link.symlink_to(app_password)
        fails(test_src(example,grant,env|{"TERN_PG_PASSWORD_FILE":str(link)}))
        link.unlink();os.link(app_password,link)
        fails(test_src(example,grant,env));link.unlink()
        app_password.chmod(0o644);fails(test_src(example,grant,env));app_password.chmod(0o600)
        cert.chmod(0o644);fails(test_src(example,grant,env));cert.chmod(0o600)
        p.chmod(0o755);fails(test_src(example,grant,env));p.chmod(0o700)
        for manifest in ["","[permissions]\ndatabase_memory=true\n",'[permissions]\ndatabase_postgres="other"\n','[permissions]\ndatabase_postgres="../ledger"\n']:
            denied(test_src(example,manifest,env,"check"))
        denied(test_src('use std.db\nlet name = "ledger"\ndb.pg_open(name)',grant,env,"check"))
        denied(test_src('use std.db\nprint(db.pg_query("SELECT 1"))',grant,env,"check"))
        denied(test_src('use std.db\ndb.pg_open("ledger")\nlet sql = "SELECT 1"\nprint(db.pg_query(sql))',grant,env,"check"))
        denied(test_src(example,grant,env,"check",("--target","wasm")))
        denied(test_src(example+'\nprint(db.query("SELECT 1"))',grant+"database_memory=true\n",env,"check"))
        denied(test_src('use std.http\n'+example+'\nprint(http.serve(8888,"x",1))',grant+'network_listen=["127.0.0.1:8888"]\n',env,"check"))
        r=test_src(example,grant,env,"context");check(r.returncode==0,r)
        context=json.loads(r.stdout)
        check("database.postgres" in r.stdout and '"database_postgres":["ledger"]' in r.stdout)
        # Independent command grant and separate least-privilege writer role.
        psql("postgres","CREATE ROLE tern_writer LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION PASSWORD 'synthetic-writer-Password94'")
        psql("ledger","GRANT SELECT,INSERT,UPDATE,DELETE ON scores TO tern_writer; GRANT SELECT ON scores TO tern_app")
        writer_pw=p/"writer-password";writer_pw.write_text("synthetic-writer-Password94\n");writer_pw.chmod(0o600)
        writer=env|{"TERN_PG_USER":"tern_writer","TERN_PG_PASSWORD_FILE":str(writer_pw),"TERN_ALLOW_PG_WRITE":"ledger"}
        wg=grant+"database_postgres_write=true\n"
        def commands(body):return 'use std.db\ndb.pg_open("ledger")\n'+body+'\n'
        def command(sql):return commands("print(db.pg_exec("+json.dumps(sql)+"))")
        insert=commands('print(db.pg_bind_int("INSERT INTO scores(value) VALUES ($1::bigint)", 7))')
        denied(test_src(insert,grant,writer,"check"))
        denied(test_src(insert,grant+"database_postgres_write=false\n",writer,"check"))
        fails(test_src(insert,wg,{a:b for a,b in writer.items() if a!="TERN_ALLOW_PG_WRITE"}))
        fails(test_src(insert,wg,writer|{"TERN_ALLOW_PG_WRITE":"other"}))
        fails(test_src(insert,wg,env|{"TERN_ALLOW_PG_WRITE":"ledger"}))
        check(psql("ledger","SELECT count(*) FROM scores")=="2\n","denied writes changed state")
        r=test_src(commands('print(db.pg_bind_int("INSERT INTO scores(value) VALUES ($1::bigint)", 7))\nprint(db.pg_bind_int("UPDATE scores SET value=value+1 WHERE value=$1::bigint", 7))\nprint(db.pg_query("SELECT CAST(sum(value) AS bigint) FROM scores"))\nprint(db.pg_bind_int("DELETE FROM scores WHERE value=$1::bigint", 8))\nprint(db.pg_exec("UPDATE scores SET value=value WHERE value=99999"))'),wg,writer)
        check(r.returncode==0 and r.stdout=="1\n1\n68\n1\n0\n",r)
        check(psql("ledger","SELECT count(*) FROM scores")=="2\n")
        r=test_src(commands('print(db.pg_exec("BEGIN"))\nprint(db.pg_bind_int("INSERT INTO scores VALUES ($1::bigint)", 9))\nprint(db.pg_exec("COMMIT"))'),wg,writer)
        check(r.returncode==0 and r.stdout=="0\n1\n0\n",r)
        check(psql("ledger","SELECT count(*) FROM scores WHERE value=9")=="1\n")
        # Closing an open transaction after shape/error must roll it back.
        fails(test_src(commands('print(db.pg_exec("BEGIN"))\nprint(db.pg_bind_int("INSERT INTO scores VALUES ($1::bigint)", 10))\nprint(db.pg_exec("SELECT 1"))'),wg,writer))
        check(psql("ledger","SELECT count(*) FROM scores WHERE value=10")=="0\n")
        r=test_src(commands('print(db.pg_exec("BEGIN"))\nprint(db.pg_exec("INSERT INTO scores VALUES (11)"))\nprint(db.pg_exec("ROLLBACK"))'),wg,writer)
        check(r.returncode==0 and r.stdout=="0\n1\n0\n",r)
        check(psql("ledger","SELECT count(*) FROM scores WHERE value=11")=="0\n")
        for sql in ["SELECT 1","SELECT NULL","INSERT INTO scores VALUES (12); INSERT INTO scores VALUES (13)","CREATE TABLE forbidden(x int)","INSERT INTO scores VALUES ('not_int')","COPY scores TO STDOUT"]:
            fails(test_src(command(sql),wg,writer))
        check(psql("ledger","SELECT count(*) FROM scores WHERE value IN (12,13)")=="0\n")
        r=test_src(command("DELETE FROM scores WHERE value=9"),wg,writer)
        check(r.returncode==0 and r.stdout=="1\n",r)
        check(psql("ledger","SELECT count(*) FROM scores")=="2\n")
        r=test_src(insert,wg,writer,"context");check(r.returncode==0,r)
        check("database.postgres.write" in r.stdout)
        denied(test_src(commands('let sql = "DELETE FROM scores"\nprint(db.pg_exec(sql))'),wg,writer,"check"))
        denied(test_src(insert,wg,writer,"check",("--target","wasm")))
        # Native affine Text prepared parameters and bounded single-row Text result.
        psql("ledger","CREATE TABLE notes(id bigint PRIMARY KEY, body text NOT NULL); GRANT SELECT ON notes TO tern_app; GRANT SELECT,INSERT,UPDATE,DELETE ON notes TO tern_writer")
        text_prefix='use std.db\nuse std.text\ndb.pg_open("ledger")\n'
        weird="O'Reilly 🌊; DROP TABLE notes; --"
        text_code=text_prefix+'let title=text.new('+json.dumps(weird,ensure_ascii=False)+')\n'+'''print(db.pg_bind_int_text("INSERT INTO notes(id,body) VALUES ($1::bigint,$2::text)",1,title))
let saved=db.pg_query_text_int("SELECT body FROM notes WHERE id=$1::bigint",1)
text.print(saved)
let same=db.pg_query_text_owned("SELECT body FROM notes WHERE body=$1::text",title)
text.print(same)
assert(text.live()==3)
let empty=text.new("")
print(db.pg_bind_text_owned("UPDATE notes SET body=$1::text WHERE id=1",empty))
let blank=db.pg_query_text("SELECT body FROM notes WHERE id=1")
print(text.bytes(blank))
'''
        r=test_src(text_code,wg,writer);check(r.returncode==0 and r.stdout==f"1\n{weird}\n{weird}\n1\n0\n",r)
        check(psql("ledger","SELECT count(*) FROM notes")=="1\n")
        bind=text_prefix+'let t=text.new("deny")\nprint(db.pg_bind_int_text("INSERT INTO notes(id,body) VALUES ($1::bigint,$2::text)",2,t))'
        denied(test_src(bind,grant,writer,"check"))
        fails(test_src(bind,wg,{a:b for a,b in writer.items() if a!="TERN_ALLOW_PG_WRITE"}))
        fails(test_src(bind,wg,env|{"TERN_ALLOW_PG_WRITE":"ledger"}))
        check(psql("ledger","SELECT count(*) FROM notes WHERE id=2")=="0\n")
        r=test_src(text_prefix+'let t=db.pg_query_text("SELECT repeat(\'x\',65536)::text")\nprint(text.bytes(t))',grant,env);check(r.returncode==0 and r.stdout=="65536\n",r)
        for sql in ["SELECT repeat('x',65537)::text","SELECT NULL::text","SELECT 1::bigint","SELECT 'a'::text UNION ALL SELECT 'b'::text","SELECT 'a'::text, 'b'::text","SELECT 'a'::text WHERE false"]:
            fails(test_src(text_prefix+'let t=db.pg_query_text('+json.dumps(sql)+')\ntext.print(t)',grant,env))
        denied(test_src(text_prefix+'let sql="SELECT \'x\'::text"\nlet t=db.pg_query_text(sql)',grant,env,"check"))
        denied(test_src(text_prefix+'let t=db.pg_query_text_owned("SELECT $1::text",text.new("x"))',grant,env,"check"))
        denied(test_src(text_prefix+'let t=text.new("x")\nlet u=move(t)\nlet x=db.pg_query_text_owned("SELECT $1::text",t)',grant,env,"check"))
        denied(test_src(text_prefix+'let t=db.pg_query_text("SELECT \'x\'::text")',grant,env,"check",("--target","wasm")))
        r=test_src(text_prefix+'let t=db.pg_query_text_int("SELECT $1::text",42)\ntext.print(t)',grant,env);check(r.returncode==0 and r.stdout=="42\n",r)
        fails(test_src(text_prefix+'print(db.pg_exec("BEGIN"))\nlet t=text.new("rollback")\nprint(db.pg_bind_int_text("INSERT INTO notes(id,body) VALUES ($1,$2)",3,t))\nlet bad=db.pg_query_text("SELECT NULL::text")',wg,writer))
        check(psql("ledger","SELECT count(*) FROM notes WHERE id=3")=="0\n")
        # Build and run a durable binary separately; PG library must be lazy (not DT_NEEDED).
        binary=p/"app";r=test_src(example,grant,env,"build",("--profile","size","-o",str(binary)))
        check(r.returncode==0,r)
        r=cmd([binary],env);check(r.returncode==0 and r.stdout=="2\n1\n",r)
        check("libpq" not in must(["ldd",binary]))
        # Trust the actual replacement cert but require localhost; verify-full
        # must reject a server certificate that is valid only for other.invalid.
        must([BIN/"pg_ctl","-D",p/"data","-m","fast","-w","-t","10","stop"],baseenv)
        started=False
        must([BIN/"pg_ctl","-D",p/"data","-l",p/"server.log","-o",f"-h 127.0.0.1 -k '' -p {port} -c ssl=on -c ssl_cert_file={wrong_cert} -c ssl_key_file={wrong_key}","-w","-t","10","start"],baseenv,20)
        started=True
        fails(test_src(example,grant,env|{"TERN_PG_CA_FILE":str(wrong_cert)}))
        print(f"PostgreSQL: {checks} real TLS, integer binding, result/error, permission, deadline, lazy-load and generated binary checks passed; binary {binary.stat().st_size} bytes.")
    finally:
        if started:must([BIN/"pg_ctl","-D",p/"data","-m","fast","-w","-t","10","stop"],baseenv)
