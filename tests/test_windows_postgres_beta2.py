#!/usr/bin/env python3
"""Actual native Windows PostgreSQL 17 isolated TLS and SCRAM integration."""
import json, os, pathlib, socket, subprocess, sys, tempfile, time
from private_windows_fixture import private_acl, private_dir_acl

assert os.name == "nt"
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(sys.argv[1]).resolve()
BIN=pathlib.Path(os.environ["TERN_PG_TEST_BIN"])
PRIVATE=pathlib.Path(os.environ["TERN_PG_TEST_PRIVATE"])
DLL=pathlib.Path(os.environ["TERN_PG_TEST_DLL"])
OPENSSL=os.environ["TERN_OPENSSL"]
base={k:v for k,v in os.environ.items() if not k.upper().startswith(("PG","TERN_PG_","TERN_ALLOW_PG"))}
base["LC_ALL"]="C"
checks=0

def check(ok, detail=""):
    global checks
    assert ok,detail
    checks+=1

def run(args, env=None, ok=True, timeout=90):
    # No inherited stdout/stderr pipes: pg_ctl can start a child process which
    # outlives it; an inherited write handle must not make communicate() hang.
    # No interactive password prompt; do not print command arguments with creds.
    argv=list(map(str,args))
    label=pathlib.Path(argv[0]).name
    print(f"BEGIN {label} check={checks+1}",flush=True)
    started=time.monotonic()
    with tempfile.TemporaryFile() as out,tempfile.TemporaryFile() as err:
        child=subprocess.Popen(argv,env=env or base,stdin=subprocess.DEVNULL,stdout=out,stderr=err)
        try:
            code=child.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            child.kill()
            child.wait(timeout=10)
            raise RuntimeError(f"{label} exceeded {timeout}s without exit") from None
        out.seek(0);err.seek(0)
        p=subprocess.CompletedProcess(argv,code,out.read().decode("utf-8","replace"),err.read().decode("utf-8","replace"))
    print(f"END {label} check={checks+1} rc={code} elapsed={time.monotonic()-started:.2f}s",flush=True)
    check((p.returncode==0)==ok,(label,p.returncode,p.stdout,p.stderr))
    return p

def pg(name,*args,**kw):return run([BIN/(name+".exe"),*args],**kw)

def fail(exe, env):
    r=run([exe],env=env,ok=False)
    check(r.returncode==72 and "TERN-R0302" in r.stderr,r)
    check("synthetic-app-only" not in r.stderr,r.stderr)

with tempfile.TemporaryDirectory(prefix="tern native pg ") as raw:
    p=pathlib.Path(raw); private_dir_acl(p); data=p/"data"; project=p/"src";project.mkdir()
    server_pw=p/"admin.pw";server_pw.write_bytes(b"synthetic-admin-Password73\n");private_acl(server_pw)
    app_pw=PRIVATE/"app-password";app_pw.write_bytes(b"synthetic-app-only-Password91\n")
    writer_pw=PRIVATE/"writer-password";writer_pw.write_bytes(b"synthetic-writer-only-Password92\n")
    wrong_pw=PRIVATE/"wrong-password";wrong_pw.write_bytes(b"wrong-synthetic-password\n")
    for x in (app_pw,writer_pw,wrong_pw):private_acl(x)
    cert=PRIVATE/"ca.pem";wrong_cert=PRIVATE/"wrong-ca.pem"
    def make_cert(cert,key,host):
        run([OPENSSL,"req","-x509","-newkey","rsa:2048","-nodes","-days","1","-subj",f"/CN={host}","-addext",f"subjectAltName=DNS:{host}","-keyout",key,"-out",cert])
    key=p/"server.key";make_cert(cert,key,"localhost");make_cert(wrong_cert,p/"wrong.key","wrong.invalid")
    for x in (cert,wrong_cert,*DLL.parent.glob("*.dll")):private_acl(x)
    with socket.socket() as s:
        s.bind(("127.0.0.1",0));port=s.getsockname()[1]
    check(pg("postgres","--version").stdout.startswith("postgres (PostgreSQL) 17."))
    print("Initialize isolated PostgreSQL data directory",flush=True)
    pg("initdb","-D",data,"--auth-host=scram-sha-256","--auth-local=scram-sha-256","--username=ternadmin",f"--pwfile={server_pw}","--no-locale","--encoding=UTF8",timeout=120)
    (data/"pg_hba.conf").write_text("hostssl all all 127.0.0.1/32 scram-sha-256\nhostnossl all all 127.0.0.1/32 reject\n")
    # Copy certificate/key into the isolated PG data directory. PostgreSQL
    # process itself does not need access to app private driver/credential files.
    (data/"server.crt").write_bytes(cert.read_bytes());(data/"server.key").write_bytes(key.read_bytes())
    private_dir_acl(data)
    for x in (data/"server.crt",data/"server.key"):private_acl(x)
    with (data/"postgresql.conf").open("a") as f:
        f.write(f"\nlisten_addresses='127.0.0.1'\nport={port}\nssl=on\nssl_cert_file='server.crt'\nssl_key_file='server.key'\n")
    started=False
    try:
        pg("pg_ctl","-D",data,"-l",p/"server.log","-w","-t","15","start",timeout=35);started=True
        admin=base|{"PGPASSWORD":"synthetic-admin-Password73","PGSSLMODE":"verify-full","PGSSLROOTCERT":str(cert)}
        def sql(db, query):return pg("psql","-X","-w","-h","localhost","-p",port,"-d",db,"-U","ternadmin","-v","ON_ERROR_STOP=1","-At","-c",query,env=admin).stdout.strip()
        sql("postgres","CREATE ROLE tern_app LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION PASSWORD 'synthetic-app-only-Password91'")
        sql("postgres","CREATE ROLE tern_writer LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION PASSWORD 'synthetic-writer-only-Password92'")
        sql("postgres","CREATE DATABASE ledger")
        sql("ledger","REVOKE CREATE ON SCHEMA public FROM PUBLIC; CREATE TABLE scores(value bigint); INSERT INTO scores VALUES(18),(42); GRANT SELECT ON scores TO tern_app; GRANT SELECT,INSERT,UPDATE,DELETE ON scores TO tern_writer")
        env=base|{"TERN_ALLOW_PG":"ledger","TERN_PG_USER":"tern_app","TERN_PG_PORT":str(port),"TERN_PG_PASSWORD_FILE":str(app_pw),"TERN_PG_CA_FILE":str(cert),"TERN_PG_DLL":str(DLL)}
        grant='[permissions]\ndatabase_postgres="ledger"\n'
        def build(name,body,write=False,ok=True):
            source=project/"main.tern";source.write_text('use std.db\ndb.pg_open("ledger")\n'+body+'\n',encoding="utf-8")
            (project/"ternscript.toml").write_text(grant+("database_postgres_write=true\n" if write else ""),encoding="utf-8")
            exe=project/(name+".exe")
            run([CLI,"build",source,"-o",exe],ok=ok)
            return exe
        reader=build("read",'print(db.pg_query("SELECT count(*) FROM scores"))\nprint(db.pg_query_int("SELECT count(*) FROM scores WHERE value>$1::bigint",20))\nprint(db.pg_query("SELECT CASE WHEN (SELECT ssl FROM pg_stat_ssl WHERE pid=pg_backend_pid()) THEN 1 ELSE 0 END"))')
        check(run([reader],env=env).stdout.strip().splitlines()==["2","1","1"])
        for key,val in [("TERN_ALLOW_PG","wrong"),("TERN_PG_PASSWORD_FILE",str(wrong_pw)),("TERN_PG_CA_FILE",str(wrong_cert)),("TERN_PG_DLL",str(p/"libpq.dll")),("pghost","elsewhere"),("TERN_PG_PORT","0")]:
            fail(reader,env|{key:val})
        alias=PRIVATE/"alias-password";os.link(app_pw,alias)
        try:fail(reader,env)
        finally:alias.unlink()
        for idx,query in enumerate(["SELECT NULL::bigint","SELECT 1; SELECT 2","SELECT 1 FROM pg_sleep(5)","SELECT 1,2","DELETE FROM scores RETURNING value"]):
            exe=build("denied"+str(idx),"print(db.pg_query("+json.dumps(query)+"))")
            before=time.monotonic();fail(exe,env)
            if "pg_sleep" in query:check(time.monotonic()-before<6)
        body='print(db.pg_bind_int("INSERT INTO scores VALUES($1::bigint)",7))\nprint(db.pg_query("SELECT sum(value)::bigint FROM scores"))\nprint(db.pg_bind_int("DELETE FROM scores WHERE value=$1::bigint",7))'
        build("manifestdeny",body,ok=False)
        writer=build("writer",body,write=True)
        wenv=env|{"TERN_PG_USER":"tern_writer","TERN_PG_PASSWORD_FILE":str(writer_pw),"TERN_ALLOW_PG_WRITE":"ledger"}
        fail(writer,env|{"TERN_ALLOW_PG_WRITE":"ledger"})
        fail(writer,wenv|{"TERN_ALLOW_PG_WRITE":"wrong"})
        check(sql("ledger","SELECT count(*) FROM scores")=="2")
        check(run([writer],env=wenv).stdout.strip().splitlines()==["1","67","1"])
        check(sql("ledger","SELECT count(*) FROM scores")=="2")
        print(f"PASS {checks} actual Windows PostgreSQL 17 TLS/SCRAM, prepared queries, grant denials and bounded I/O checks")
    finally:
        if started or (data/"postmaster.pid").exists():
            pg("pg_ctl","-D",data,"-m","fast","-w","-t","15","stop",timeout=35)
