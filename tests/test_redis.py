#!/usr/bin/env python3
"""Real isolated rootless Redis TLS/ACL and generated native TernScript tests."""
import contextlib,json,os,pathlib,socket,ssl,subprocess,tempfile,threading,time
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
SERVER=pathlib.Path(os.environ.get("TERN_REDIS_SERVER",ROOT.parent/".tern-redis/root/usr/bin/redis-server")).absolute()
LIB=os.environ.get("TERN_REDIS_TEST_LIB",str(ROOT.parent/".tern-redis/root/usr/lib/x86_64-linux-gnu"))
if not SERVER.is_file():raise SystemExit("Set TERN_REDIS_SERVER to trusted local Redis server with TLS")
baseenv={k:v for k,v in os.environ.items() if not k.startswith(("REDIS","TERN_ALLOW_REDIS","TERN_REDIS_"))}
serverenv=baseenv|{"LD_LIBRARY_PATH":LIB}
grant='[permissions]\ndatabase_redis="cache"\n'
example=(ROOT/"examples/redis/main.tern").read_text()
checks=0
def check(ok,detail=""):
    global checks
    assert ok,detail
    checks+=1
def run(args,env=baseenv,timeout=15):
    return subprocess.run(list(map(str,args)),env=env,text=True,capture_output=True,timeout=timeout)
def must(args):
    r=run(args);assert r.returncode==0,(r.stdout,r.stderr)
def private(path,data):
    path.write_text(data);path.chmod(0o600);return path
def port():
    with socket.socket() as s:
        s.bind(("127.0.0.1",0));return s.getsockname()[1]
def certs(p):
    ca=p/"ca.pem";cak=p/"ca.key"
    must(["openssl","req","-x509","-newkey","ec","-pkeyopt","ec_paramgen_curve:prime256v1","-nodes","-days","1","-subj","/CN=TernTestCA","-addext","basicConstraints=critical,CA:TRUE","-addext","keyUsage=critical,keyCertSign,cRLSign","-keyout",cak,"-out",ca])
    def leaf(host):
        key=p/(host+".key");csr=p/(host+".csr");cert=p/(host+".pem")
        ext=private(p/(host+".ext"),f"basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature\nextendedKeyUsage=serverAuth\nsubjectAltName=DNS:{host}\n")
        must(["openssl","req","-new","-newkey","ec","-pkeyopt","ec_paramgen_curve:prime256v1","-nodes","-subj",f"/CN={host}","-keyout",key,"-out",csr])
        must(["openssl","x509","-req","-in",csr,"-CA",ca,"-CAkey",cak,"-CAcreateserial","-days","1","-extfile",ext,"-out",cert])
        cert.chmod(0o600);key.chmod(0o600)
        return cert,key
    ca.chmod(0o600);cak.chmod(0o600)
    return ca,leaf("localhost"),leaf("wrong.invalid")
def frame(*args):
    args=[a if isinstance(a,bytes) else str(a).encode() for a in args]
    return b"*"+str(len(args)).encode()+b"\r\n"+b"".join(b"$"+str(len(a)).encode()+b"\r\n"+a+b"\r\n" for a in args)
def read_resp(r):
    hdr=r.readline(1024)
    assert hdr.endswith(b"\r\n"),hdr
    if hdr.startswith(b"$"):
        n=int(hdr[1:-2])
        if n<0:return None
        data=r.read(n);assert r.read(2)==b"\r\n";return data
    if hdr.startswith(b":"):return int(hdr[1:-2])
    return hdr[:-2]
def client(port,ca,user="admin",password="synthetic-admin-secret"):
    context=ssl.create_default_context(cafile=str(ca))
    s=context.wrap_socket(socket.create_connection(("127.0.0.1",port),timeout=3),server_hostname="localhost")
    s.sendall(frame("AUTH",user,password));r=s.makefile("rb")
    auth=read_resp(r)
    if auth!=b"+OK":r.close();s.close();raise ValueError("auth failed")
    return s,r
def admin(port,ca,*args):
    s,r=client(port,ca)
    try:s.sendall(frame(*args));return read_resp(r)
    finally:r.close();s.close()
@contextlib.contextmanager
def redis_server(p,ca,leaf,acl,listen,protocol=None):
    cert,key=leaf
    args=[SERVER,"--bind","127.0.0.1","--port","0","--tls-port",str(listen),
          "--tls-cert-file",cert,"--tls-key-file",key,"--tls-ca-cert-file",ca,
          "--tls-auth-clients","no","--protected-mode","yes","--daemonize","no",
          "--save","","--appendonly","no","--maxmemory","32mb","--maxmemory-policy","noeviction",
          "--aclfile",acl,"--dir",p,"--logfile",p/"redis.log","--pidfile",p/"redis.pid"]
    if protocol:args+=["--tls-protocols",protocol]
    proc=subprocess.Popen(list(map(str,args)),env=serverenv,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    try:
        end=time.monotonic()+6
        while True:
            if proc.poll() is not None:raise RuntimeError((p/"redis.log").read_text())
            try:
                with socket.create_connection(("127.0.0.1",listen),timeout=.1):break
            except OSError:
                if time.monotonic()>end:raise RuntimeError((p/"redis.log").read_text())
                time.sleep(.05)
        yield
    finally:
        proc.terminate()
        try:proc.wait(timeout=5)
        except subprocess.TimeoutExpired:proc.kill();proc.wait()
def source(key,op="get_int"):
    return f'use std.db\ndb.redis_open("cache")\nprint(db.redis_{op}("{key}"))\n'
def fail(r):
    check(r.returncode==72 and "TERN-R0303" in r.stderr,(r.returncode,r.stdout,r.stderr))
    check("synthetic-" not in r.stderr and str(p) not in r.stderr,r.stderr)
def deny(r):
    check(r.returncode!=0 and "TERN-E" in r.stderr,(r.returncode,r.stderr))
with tempfile.TemporaryDirectory(prefix="ternredis.") as d:
    p=pathlib.Path(d);proj=p/"project";proj.mkdir()
    ca,leaf,wrong_leaf=certs(p)
    wrong_ca=private(p/"bad-ca.pem","not a certificate\n")
    other_ca=p/"other-ca.pem";other_key=p/"other-ca.key"
    must(["openssl","req","-x509","-newkey","ec","-pkeyopt","ec_paramgen_curve:prime256v1","-nodes","-days","1","-subj","/CN=OtherTestCA","-addext","basicConstraints=critical,CA:TRUE","-addext","keyUsage=critical,keyCertSign,cRLSign","-keyout",other_key,"-out",other_ca])
    other_ca.chmod(0o600);other_key.chmod(0o600)
    pw=private(p/"password","synthetic-app-secret\n")
    badpw=private(p/"bad-password","synthetic-wrong-secret\n")
    acl=private(p/"users.acl","user default off\nuser admin on >synthetic-admin-secret ~* +@all\nuser tern_app on >synthetic-app-secret ~cache:* -@all +get +set +exists\nuser read_only on >synthetic-app-secret ~cache:* -@all +get +exists\n")
    listen=port()
    env=baseenv|{"TERN_ALLOW_REDIS":"cache","TERN_REDIS_PORT":str(listen),"TERN_REDIS_USER":"tern_app","TERN_REDIS_PASSWORD_FILE":str(pw),"TERN_REDIS_CA_FILE":str(ca)}
    def test(code,manifest=grant,e=env,action="run",extra=()):
        f=proj/"main.tern";f.write_text(code);(proj/"ternscript.toml").write_text(manifest)
        return run([CLI,action,f,*extra],e,25)
    with redis_server(p,ca,leaf,acl,listen):
        expected_version=os.environ.get("TERN_REDIS_TEST_VERSION","8.0.2")
        assert all(part.isdigit() for part in expected_version.split(".")) and len(expected_version.split("."))==3
        check(b"redis_version:"+expected_version.encode("ascii")+b"\r\n" in admin(listen,ca,"INFO","server"))
        r=test(example);check(r.returncode==0 and r.stdout=="42\n1\n",r)
        check(admin(listen,ca,"GET","cache:score")==b"42")
        check(admin(listen,ca,"EXISTS","score")==0)
        r=test('use std.db\ndb.redis_open("cache")\nprint(db.redis_set_int("minimum", -9223372036854775807-1))\nprint(db.redis_get_int("minimum"))\nprint(db.redis_set_int("maximum",9223372036854775807))\nprint(db.redis_get_int("maximum"))')
        check(r.returncode==0 and r.stdout=="1\n-9223372036854775808\n1\n9223372036854775807\n",r)
        r=test(source("missing","exists"));check(r.returncode==0 and r.stdout=="0\n",r)
        fail(test(source("missing")))
        for value in [b"01",b"+1",b"-0",b"abc",b"9"*21,b"9"*100000,b"",b"9223372036854775808",b"\xff"]:
            check(admin(listen,ca,"SET","cache:bad",value)==b"+OK")
            fail(test(source("bad")))
        check(admin(listen,ca,"LPUSH","cache:list","x")==1)
        fail(test(source("list")))
        for k,v in [("TERN_ALLOW_REDIS","other"),("TERN_REDIS_PORT","05432"),("TERN_REDIS_PORT","0"),("TERN_REDIS_USER","default"),("TERN_REDIS_USER","invalid user"),("TERN_REDIS_PASSWORD_FILE",str(badpw)),("TERN_REDIS_CA_FILE",str(wrong_ca)),("TERN_REDIS_CA_FILE",str(other_ca)),("REDIS_URL","redis://elsewhere")]:
            fail(test(example,e=env|{k:v}))
        for k in ["TERN_ALLOW_REDIS","TERN_REDIS_PORT","TERN_REDIS_USER","TERN_REDIS_PASSWORD_FILE","TERN_REDIS_CA_FILE"]:
            fail(test(example,e={a:b for a,b in env.items() if a!=k}))
        r=test(source("score"),e=env|{"TERN_REDIS_USER":"read_only"});check(r.returncode==0 and r.stdout=="42\n",r)
        fail(test(example,e=env|{"TERN_REDIS_USER":"read_only"}))
        # Server independently restricts keys and commands even for authenticated app role.
        s,r=client(listen,ca,"tern_app","synthetic-app-secret")
        try:
            for args in [("GET","other:score"),("CONFIG","GET","port"),("FLUSHALL",)]:
                s.sendall(frame(*args));check(read_resp(r).startswith(b"-NOPERM"))
        finally:r.close();s.close()
        symlink=p/"link";symlink.symlink_to(pw)
        fail(test(example,e=env|{"TERN_REDIS_PASSWORD_FILE":str(symlink)}));symlink.unlink()
        os.link(pw,symlink);fail(test(example));symlink.unlink()
        pw.chmod(0o644);fail(test(example));pw.chmod(0o600)
        ca.chmod(0o644);fail(test(example));ca.chmod(0o600)
        p.chmod(0o755);fail(test(example));p.chmod(0o700)
        # Plain TCP cannot authenticate or change data.
        with socket.create_connection(("127.0.0.1",listen),timeout=2) as raw:
            raw.sendall(frame("SET","cache:score","99"))
            try:data=raw.recv(64)
            except (ConnectionResetError,TimeoutError):data=b""
            check(not data.startswith(b"+OK"))
        check(admin(listen,ca,"GET","cache:score")==b"42")
        for m in ["","[permissions]\ndatabase_memory=true\n","[permissions]\ndatabase_postgres=\"cache\"\n","[permissions]\ndatabase_redis=\"elsewhere\"\n","[permissions]\ndatabase_redis=\"../cache\"\n"]:
            deny(test(example,m,action="check"))
        for code in [
            'use std.db\nlet k = "cache"\ndb.redis_open(k)',
            'use std.db\ndb.redis_open("cache")\nlet k="score"\ndb.redis_get_int(k)',
            'use std.db\ndb.redis_open("cache")\ndb.redis_get_int("other:score")',
            'use std.db\ndb.redis_get_int("score")',
            example+'\nprint(db.query("SELECT 1"))',
            example+'\ndb.pg_open("cache")',
            'use std.http\n'+example+'\nprint(http.serve(8888,"x",1))',
            'use std.text\n'+example+'\nlet t=text.new("x")',
        ]:deny(test(code,grant+'database_memory=true\ndatabase_postgres="cache"\nnetwork_listen=["127.0.0.1:8888"]\n',action="check"))
        deny(test(example,action="check",extra=("--target","wasm")))
        r=test(example,action="context");check(r.returncode==0,r)
        context=json.loads(r.stdout);check("database.redis" in context["effects"]["required"] and "database.memory" not in context["effects"]["required"] and context["effects"]["database_redis"]==["cache"])
        fail(test('use std.db\nprint(db.redis_get_int("score"))\ndb.redis_open("cache")'))
        fail(test('use std.db\ndb.redis_open("cache")\ndb.redis_open("cache")'))
        app=p/"app";r=test(example,action="build",extra=("--profile","size","-o",str(app)));check(r.returncode==0,r)
        r=run([app],env);check(r.returncode==0 and r.stdout=="42\n1\n",r)
        check(b"synthetic-app-secret" not in app.read_bytes())
        size=app.stat().st_size
    # Actual server restricted to a single allowed TLS version on each run.
    for protocol in ("TLSv1.2","TLSv1.3"):
        with redis_server(p,ca,leaf,acl,listen,protocol):
            r=run([app],env);check(r.returncode==0 and r.stdout=="42\n1\n",(protocol,r))
    # Correct CA but certificate hostname mismatch.
    with redis_server(p,ca,wrong_leaf,acl,listen):
        fail(test(example))
    # Trusted local TLS peer stalls after AUTH; whole deadline must not extend.
    # Not a substitute for Redis server checks above; probes client transport bound.
    listen2=port();ready=threading.Event();errors=[]
    def stall(after_auth=False):
        try:
            with socket.socket() as s:
                s.bind(("127.0.0.1",listen2));s.listen();s.settimeout(5);ready.set()
                c,_=s.accept()
                ctx=ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER);ctx.load_cert_chain(*map(str,leaf))
                with ctx.wrap_socket(c,server_side=True) as tls:
                    tls.settimeout(4);tls.recv(4096)
                    if after_auth:tls.sendall(b"+OK\r\n");tls.recv(4096)
                    time.sleep(3.5)
        except Exception as e:errors.append(repr(e));ready.set()
    th=threading.Thread(target=stall);th.start();assert ready.wait(3)
    before=time.monotonic();r=run([app],env|{"TERN_REDIS_PORT":str(listen2)},timeout=7)
    fail(r);check(time.monotonic()-before<5,"deadline");th.join(6);check(not th.is_alive() and not errors,errors)
    listen2=port();ready.clear();errors.clear()
    th=threading.Thread(target=stall,args=(True,));th.start();assert ready.wait(3)
    before=time.monotonic();r=run([app],env|{"TERN_REDIS_PORT":str(listen2)},timeout=7)
    fail(r);check(time.monotonic()-before<5,"query deadline");th.join(6);check(not th.is_alive() and not errors,errors)
print(f"Redis: {checks} real TLS, ACL, namespace, typed value, error, permission and deadline checks passed; native binary {size} bytes.")
