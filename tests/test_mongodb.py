#!/usr/bin/env python3
"""Actual rootless MongoDB 7.0.50, pinned C driver 1.30.4, TLS and SCRAM."""
import contextlib,json,os,pathlib,socket,subprocess,tempfile,threading,time
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
BASE=pathlib.Path(os.environ.get("TERN_MONGO_TEST_BASE",ROOT.parent/".tern-mongodb")).resolve()
SERVER=BASE/"mongo7/root/usr/bin/mongod";LIB=BASE/"root/usr/lib/x86_64-linux-gnu";HDR=BASE/"root/usr/include"
assert SERVER.is_file() and (LIB/"libmongoc-1.0.so.0").is_file()
if os.getuid()==0:raise SystemExit("Run as non-root")
baseenv={k:v for k,v in os.environ.items() if not k.startswith(("MONGOC_","MONGODB_","TERN_MONGO_","TERN_ALLOW_MONGO","OPENSSL_")) and k not in ("SSLKEYLOGFILE","SSL_CERT_FILE","SSL_CERT_DIR","SSL_CONF")}
baseenv["LD_LIBRARY_PATH"]=str(LIB)
grant='[permissions]\ndatabase_mongodb="ledger"\n';write_grant=grant+'database_mongodb_write=true\n';delete_grant=write_grant+'database_mongodb_delete=true\n'
example=(ROOT/"examples/mongodb/main.tern").read_text();write_example=(ROOT/"examples/mongodb_write/main.tern").read_text()
checks=0
def check(ok,detail=None):
    global checks
    assert ok,detail
    checks+=1
def run(args,env=baseenv,timeout=25):
    return subprocess.run(list(map(str,args)),env=env,text=True,capture_output=True,timeout=timeout)
def must(args,env=baseenv,timeout=25):
    r=run(args,env,timeout);assert r.returncode==0,(r.stdout,r.stderr);return r.stdout
def private(p,data):
    p.write_text(data);p.chmod(0o600);return p
def port():
    with socket.socket() as s:s.bind(("127.0.0.1",0));return s.getsockname()[1]
def certs(p):
    ca=p/"ca.pem";key=p/"ca.key"
    must(["openssl","req","-x509","-newkey","ec","-pkeyopt","ec_paramgen_curve:prime256v1","-nodes","-days","1","-subj","/CN=TernMongoCA","-addext","basicConstraints=critical,CA:TRUE","-keyout",key,"-out",ca])
    wrong=p/"wrongca.pem"
    must(["openssl","req","-x509","-newkey","ec","-pkeyopt","ec_paramgen_curve:prime256v1","-nodes","-days","1","-subj","/CN=TernMongoWrongCA","-addext","basicConstraints=critical,CA:TRUE","-keyout",p/"wrongca.key","-out",wrong])
    def leaf(host,ip):
        k=p/(host+".key");csr=p/(host+".csr");cert=p/(host+".pem")
        ext=private(p/(host+".ext"),"basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature\nextendedKeyUsage=serverAuth\nsubjectAltName=DNS:"+host+(",IP:127.0.0.1" if ip else "")+"\n")
        must(["openssl","req","-new","-newkey","ec","-pkeyopt","ec_paramgen_curve:prime256v1","-nodes","-subj",f"/CN={host}","-keyout",k,"-out",csr])
        must(["openssl","x509","-req","-in",csr,"-CA",ca,"-CAkey",key,"-CAcreateserial","-days","1","-extfile",ext,"-out",cert])
        return private(p/(host+"-combined.pem"),cert.read_text()+k.read_text())
    ca.chmod(0o600);wrong.chmod(0o600)
    return ca,wrong,leaf("localhost",True),leaf("wrong.invalid",False)
def fails(r,deadline=False):
    check(r.returncode==72 and ((deadline and not r.stderr) or "TERN-R0305" in r.stderr),(r.returncode,r.stdout,r.stderr))
    check("synthetic-mongo" not in r.stderr and str(p) not in r.stderr,r.stderr)
def deny(r):check(r.returncode!=0 and "TERN-E" in r.stderr,(r.returncode,r.stderr))
with tempfile.TemporaryDirectory(prefix="ternmongo.",dir=ROOT.parent) as d:
    p=pathlib.Path(d);p.chmod(0o700);(p/"db").mkdir();proj=p/"project";proj.mkdir()
    ca,wrongca,leaf,wronghost=certs(p)
    rp=private(p/"reader","synthetic-mongo-2@:/?#\n");wp=private(p/"writer","synthetic-mongo-3\n");bad=private(p/"bad","synthetic-mongo-wrong\n")
    mp=private(p/"mutator","synthetic-mongo-4\n")
    listen=port()
    env=baseenv|{"TERN_ALLOW_MONGO":"ledger","TERN_MONGO_PORT":str(listen),"TERN_MONGO_USER":"tern_smoke_reader","TERN_MONGO_PASSWORD_FILE":str(rp),"TERN_MONGO_CA_FILE":str(ca)}
    writer=env|{"TERN_MONGO_USER":"tern_smoke_writer","TERN_MONGO_PASSWORD_FILE":str(wp),"TERN_ALLOW_MONGO_WRITE":"ledger"}
    deleter=writer|{"TERN_ALLOW_MONGO_DELETE":"ledger"}
    mutator=deleter|{"TERN_MONGO_USER":"tern_smoke_mutator","TERN_MONGO_PASSWORD_FILE":str(mp)}
    seed=p/"seed";must(["cc","-Wall","-Wextra","-Werror","-O2","-I"+str(HDR/"libmongoc-1.0"),"-I"+str(HDR/"libbson-1.0"),ROOT/"tests/mongodb_seed.c","-L"+str(LIB),"-Wl,-rpath-link,"+str(LIB),"-lmongoc-1.0","-lbson-1.0","-o",seed])
    def test(code,m=grant,e=env,action="run",extra=()):
        f=proj/"main.tern";f.write_text(code);(proj/"ternscript.toml").write_text(m)
        return run([CLI,action,f,*extra],e)
    def op(name,key,val=None,col="scores"):
        return 'use std.db\ndb.mongo_open("ledger")\nprint(db.'+name+'('+json.dumps(col)+','+json.dumps(key)+('' if val is None else ','+str(val))+'))\n'
    @contextlib.contextmanager
    def server(cert):
        log=p/"server.log";log.unlink(missing_ok=True)
        proc=subprocess.Popen(list(map(str,[SERVER,"--dbpath",p/"db","--bind_ip","127.0.0.1","--port",listen,"--nounixsocket","--wiredTigerCacheSizeGB","0.25","--auth","--tlsMode","requireTLS","--tlsCertificateKeyFile",cert,"--tlsCAFile",ca,"--tlsAllowConnectionsWithoutCertificates","--logpath",log])),env=baseenv,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        try:
            end=time.monotonic()+60
            while True:
                if proc.poll() is not None:raise RuntimeError(log.read_text())
                if log.is_file() and "Waiting for connections" in log.read_text():break
                if time.monotonic()>end:raise RuntimeError(log.read_text())
                time.sleep(.1)
            yield
        finally:
            proc.terminate()
            try:proc.wait(timeout=15)
            except subprocess.TimeoutExpired:proc.kill();proc.wait()
    with server(leaf):
        check("v7.0.50" in must([SERVER,"--version"]))
        check("seeded" in must([seed,listen,ca]))
        r=test(example);check(r.returncode==0 and r.stdout=="-9223372036854775808\n0\n",r)
        for key,want in [("probe","-9223372036854775808"),("max","9223372036854775807"),("zero","0")]:
            r=test(op("mongo_get_int",key));check(r.returncode==0 and r.stdout==want+"\n",r)
            r=test(op("mongo_exists",key));check(r.returncode==0 and r.stdout=="1\n",r)
        for key in ("badint32","badstr","badnull","extraneous","novalue","duplicate","oversize"):
            fails(test(op("mongo_get_int",key)));fails(test(op("mongo_exists",key)))
        fails(test(op("mongo_get_int","missing")))
        r=test(op("mongo_exists","missing"));check(r.returncode==0 and r.stdout=="0\n",r)
        code=op("mongo_insert_int","forbidden",1)
        deny(test(code,e=writer,action="check"))
        for e in (env|{"TERN_ALLOW_MONGO_WRITE":"ledger"},writer|{"TERN_ALLOW_MONGO_WRITE":"other"},{k:v for k,v in writer.items() if k!="TERN_ALLOW_MONGO_WRITE"}):
            fails(test(code,write_grant,e=e))
        r=test(op("mongo_exists","forbidden"));check(r.returncode==0 and r.stdout=="0\n",r)
        r=test(write_example,write_grant,e=writer);check(r.returncode==0 and r.stdout=="1\n31\n",r)
        r=test(op("mongo_get_int","newrecord"));check(r.returncode==0 and r.stdout=="31\n",r)
        fails(test(op("mongo_insert_int","newrecord",99),write_grant,e=writer))
        r=test(op("mongo_get_int","newrecord"));check(r.returncode==0 and r.stdout=="31\n",r)
        r=test(op("mongo_insert_int","negative","-9223372036854775807 - 1"),write_grant,e=writer);check(r.returncode==0 and r.stdout=="1\n",r)
        r=test(op("mongo_get_int","negative"));check(r.returncode==0 and r.stdout=="-9223372036854775808\n",r)
        def multi(name,key,*args):
            return 'use std.db\ndb.mongo_open("ledger")\nprint(db.'+name+'("scores",'+json.dumps(key)+('' if not args else ','+','.join(str(v) for v in args))+'))\n'
        def out(c,want,m=grant,e=env):
            r=test(c,m,e=e);check(r.returncode==0 and r.stdout==str(want)+"\n",r)
        out(multi("mongo_insert_int","casrecord",17),1,write_grant,writer)
        out(multi("mongo_update_int","casrecord",18,19),0,write_grant,writer)
        out(multi("mongo_get_int","casrecord"),17)
        out(multi("mongo_update_int","casrecord",17,19),1,write_grant,mutator)
        out(multi("mongo_update_int","casrecord",19,19),1,write_grant,writer)
        out(multi("mongo_get_int","casrecord"),19)
        out(multi("mongo_update_int","missing",1,2),0,write_grant,writer)
        for key in ("badint32","extraneous","duplicate","novalue"):
            out(multi("mongo_update_int",key,1,99),0,write_grant,writer)
            out(multi("mongo_delete_int",key,1),0,delete_grant,deleter)
        deny(test(multi("mongo_update_int","casrecord",19,20),action="check"))
        fails(test(multi("mongo_update_int","casrecord",19,20),write_grant,e=env|{"TERN_ALLOW_MONGO_WRITE":"ledger"}))
        delete=multi("mongo_delete_int","casrecord",19)
        deny(test(delete,write_grant,e=deleter,action="check"))
        fails(test(delete,delete_grant,e=writer))
        fails(test(delete,delete_grant,e=deleter|{"TERN_ALLOW_MONGO_DELETE":"other"}))
        fails(test(delete,delete_grant,e=mutator)) # real role lacks remove
        out(multi("mongo_delete_int","casrecord",18),0,delete_grant,deleter)
        out(multi("mongo_get_int","casrecord"),19)
        out(delete,1,delete_grant,deleter)
        out(multi("mongo_exists","casrecord"),0)
        out(delete,0,delete_grant,deleter)
        out(multi("mongo_get_int","newrecord"),31) # unrelated doc
        def case(name,key,*args):return multi(name,key,*args).replace('"scores"','"casecoll"')
        out(case("mongo_update_int","casekey",13,14),0,write_grant,writer)
        out(case("mongo_delete_int","casekey",13),0,delete_grant,deleter)
        out(case("mongo_exists","casekey"),0)
        out(case("mongo_get_int","CaseKey"),13)
        out(case("mongo_update_int","CaseKey",13,14),1,write_grant,writer)
        out(case("mongo_get_int","CaseKey"),14)

        out(multi("mongo_insert_bool","flag","true"),1,write_grant,writer)
        out(multi("mongo_get_bool","flag"),"true")
        out(multi("mongo_exists","flag"),1)
        fails(test(multi("mongo_get_int","flag")))
        fails(test(multi("mongo_get_bool","probe")))
        out(multi("mongo_update_int","flag",1,2),0,write_grant,writer)
        out(multi("mongo_update_bool","flag","false","true"),0,write_grant,writer)
        out(multi("mongo_update_bool","flag","true","false"),1,write_grant,writer)
        out(multi("mongo_get_bool","flag"),"false")
        out(multi("mongo_delete_bool","flag","true"),0,delete_grant,deleter)
        deny(test(multi("mongo_delete_bool","flag","false"),write_grant,e=deleter,action="check"))
        out(multi("mongo_delete_bool","flag","false"),1,delete_grant,deleter)
        out(multi("mongo_exists","flag"),0)
        deny(test(multi("mongo_insert_bool","flag",1),write_grant,e=writer,action="check"))
        r=test((ROOT/"examples/mongodb_mutation/main.tern").read_text(),delete_grant,e=deleter)
        check(r.returncode==0 and r.stdout=="1\n1\n20\n1\n1\ntrue\n1\n1\n",r)
        out(multi("mongo_exists","casdemo"),0);out(multi("mongo_exists","flagdemo"),0)
        r=test(delete,delete_grant,e=deleter,action="context");check(r.returncode==0,r)
        eff=json.loads(r.stdout)["effects"];check("database.mongodb.delete" in eff["required"] and "database.mongodb.write" in eff["required"],eff)
        for k,v in [("TERN_ALLOW_MONGO","other"),("TERN_MONGO_PORT","0"),("TERN_MONGO_PORT","027017"),("TERN_MONGO_PORT","27017/?tls=false"),("TERN_MONGO_USER","root"),("TERN_MONGO_USER","x@localhost"),("TERN_MONGO_PASSWORD_FILE",str(bad)),("TERN_MONGO_CA_FILE",str(wrongca)),("MONGODB_URI","mongodb://other"),("MONGOC_TRACE","1"),("SSLKEYLOGFILE",str(p/"tlssecret"))]:
            fails(test(example,e=env|{k:v}))
        openonly='use std.db\ndb.mongo_open("ledger")\n'
        fails(test(openonly,e=env|{"TERN_MONGO_PASSWORD_FILE":str(bad)}))
        fails(test(openonly,e=env|{"TERN_MONGO_CA_FILE":str(wrongca)}))
        for k in ("TERN_ALLOW_MONGO","TERN_MONGO_PORT","TERN_MONGO_USER","TERN_MONGO_PASSWORD_FILE","TERN_MONGO_CA_FILE"):
            fails(test(example,e={a:b for a,b in env.items() if a!=k}))
        link=p/"link";link.symlink_to(rp);fails(test(example,e=env|{"TERN_MONGO_PASSWORD_FILE":str(link)}));link.unlink()
        os.link(rp,link);fails(test(example));link.unlink()
        rp.chmod(0o644);fails(test(example));rp.chmod(0o600)
        ca.chmod(0o644);fails(test(example));ca.chmod(0o600)
        p.chmod(0o755);fails(test(example));p.chmod(0o700)
        for m in ("","[permissions]\ndatabase_memory=true\n","[permissions]\ndatabase_redis=\"ledger\"\n","[permissions]\ndatabase_mongodb=\"other\"\n","[permissions]\ndatabase_mongodb=\"admin\"\n"):
            deny(test(example,m,action="check"))
        for code in ['use std.db\nlet x="ledger"\ndb.mongo_open(x)','use std.db\ndb.mongo_open("ledger")\nlet key="probe"\nprint(db.mongo_get_int("scores",key))',op("mongo_get_int","$ne"),op("mongo_get_int","x",col="system.users"),op("mongo_get_int","x"*64),'use std.db\nprint(db.mongo_get_int("scores","probe"))',example+'\nprint(db.query("SELECT 1"))',example+'\ndb.pg_open("ledger")',example+'\ndb.redis_open("ledger")',example+'\ndb.maria_open("ledger")','use std.http\n'+example+'\nprint(http.serve(8888,"x",1))','use std.text\n'+example+'\nlet t=text.new("x")']:
            deny(test(code,grant+'database_memory=true\ndatabase_redis="ledger"\ndatabase_postgres="ledger"\ndatabase_mariadb="ledger"\nnetwork_listen=["127.0.0.1:8888"]\n',action="check"))
        deny(test(example,action="check",extra=("--target","wasm")))
        fails(test('use std.db\nprint(db.mongo_get_int("scores","probe"))\ndb.mongo_open("ledger")'))
        fails(test('use std.db\ndb.mongo_open("ledger")\ndb.mongo_open("ledger")'))
        r=test(write_example,write_grant,action="context");check(r.returncode==0,r)
        eff=json.loads(r.stdout)["effects"];check("database.mongodb.write" in eff["required"] and eff["database_mongodb"]==["ledger"],eff)
        app=p/"app";r=test(example,action="build",extra=("--profile","size","-o",str(app)));check(r.returncode==0,r)
        r=run([app],env);check(r.returncode==0 and r.stdout=="-9223372036854775808\n0\n",r)
        check("libmongoc" not in must(["ldd",app]) and "libbson" not in must(["ldd",app]))
        check(b"synthetic-mongo" not in app.read_bytes());size=app.stat().st_size
        # Absent driver must be a clean denied runtime, not a linker error.
        fails(run([app],{k:v for k,v in env.items() if k!="LD_LIBRARY_PATH"}))
    with server(wronghost):
        fails(test(example))
    # An unresponsive local socket must not extend end-to-end deadline.
    listen2=port();ready=threading.Event();errors=[]
    def stall():
        try:
            with socket.socket() as s:
                s.bind(("127.0.0.1",listen2));s.listen();s.settimeout(5);ready.set()
                c,_=s.accept()
                with c:time.sleep(4)
        except Exception as e:errors.append(repr(e));ready.set()
    th=threading.Thread(target=stall);th.start();assert ready.wait(3)
    before=time.monotonic();r=run([app],env|{"TERN_MONGO_PORT":str(listen2)},timeout=6)
    fails(r,deadline=True);check(time.monotonic()-before<4.5);th.join(6);check(not th.is_alive() and not errors,errors)
print(f"MongoDB: {checks} actual TLS, SCRAM, typed BSON, CAS update/delete, manifest/runtime/role, deadline and distribution checks passed; native application {size} bytes.")
