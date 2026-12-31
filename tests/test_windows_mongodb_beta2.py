#!/usr/bin/env python3
"""Real isolated native Windows MongoDB 7.0.50, TLS and SCRAM checks."""
import json, os, pathlib, socket, subprocess, sys, tempfile, time
from private_windows_fixture import private_acl

assert os.name=="nt"
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(sys.argv[1]).resolve()
SERVER=pathlib.Path(os.environ["TERN_MONGO_TEST_SERVER"])
SEED=pathlib.Path(os.environ["TERN_MONGO_TEST_SEED"])
DLL=pathlib.Path(os.environ["TERN_MONGO_TEST_DLL"])
PRIVATE=pathlib.Path(os.environ["TERN_MONGO_TEST_PRIVATE"])
OPENSSL=os.environ["TERN_OPENSSL"]
base={k:v for k,v in os.environ.items() if not k.upper().startswith(("MONGOC_","MONGODB_","TERN_MONGO_","TERN_ALLOW_MONGO","OPENSSL_","SSL_")) and k.upper()!="SSLKEYLOGFILE"}
checks=0
def check(ok,detail=""):
    global checks
    assert ok,detail
    checks+=1
def run(args,env=None,ok=True,timeout=90):
    r=subprocess.run([str(x) for x in args],env=env or base,capture_output=True,text=True,encoding="utf-8",errors="replace",timeout=timeout)
    check((r.returncode==0)==ok,(args[0],r.returncode,r.stdout,r.stderr))
    return r
def fail(exe,env):
    r=run([exe],env=env,ok=False)
    check(r.returncode==72 and ("TERN-R0305" in r.stderr or not r.stderr),r)
    check("synthetic-mongo" not in r.stderr,r.stderr)

with tempfile.TemporaryDirectory(prefix="tern mongo isolated ") as raw:
    p=pathlib.Path(raw);data=p/"data";data.mkdir();proj=p/"project";proj.mkdir()
    ca=PRIVATE/"ca.pem";cak=p/"ca.key";wrongca=PRIVATE/"wrongca.pem"
    # The pinned OpenSSL install_sw intentionally omits openssl.cnf.
    # Supply an isolated, explicit certificate-generation configuration;
    # never inherit the user's OPENSSL_CONF or modify the machine trust store.
    conf=p/"openssl-fixture.cnf"
    conf.write_text("[req]\ndistinguished_name = dn\n[dn]\n",encoding="ascii")
    cert_env=base|{"OPENSSL_CONF":str(conf)}
    def authority(cert,key,name):
        run([OPENSSL,"req","-config",conf,"-x509","-newkey","rsa:2048","-nodes","-days","1","-subj","/CN="+name,"-addext","basicConstraints=critical,CA:TRUE","-addext","keyUsage=critical,keyCertSign,cRLSign","-keyout",key,"-out",cert],env=cert_env)
    print("Generating isolated fixture certificates",flush=True)
    authority(ca,cak,"TernMongoFixtureCA");authority(wrongca,p/"wrongca.key","TernWrongMongoCA")
    key=p/"leaf.key";csr=p/"leaf.csr";cert=p/"leaf.pem";ext=p/"leaf.ext"
    ext.write_text("basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\nsubjectAltName=DNS:localhost,IP:127.0.0.1\n")
    run([OPENSSL,"req","-config",conf,"-new","-newkey","rsa:2048","-nodes","-subj","/CN=localhost","-keyout",key,"-out",csr],env=cert_env)
    run([OPENSSL,"x509","-req","-in",csr,"-CA",ca,"-CAkey",cak,"-CAcreateserial","-days","1","-extfile",ext,"-out",cert],env=cert_env)
    combined=p/"combined.pem";combined.write_bytes(cert.read_bytes()+key.read_bytes())
    rp=PRIVATE/"reader";rp.write_bytes(b"synthetic-mongo-2@:/?#\n")
    wp=PRIVATE/"writer";wp.write_bytes(b"synthetic-mongo-3\n")
    bp=PRIVATE/"bad";bp.write_bytes(b"synthetic-mongo-wrong\n")
    for x in (ca,wrongca,rp,wp,bp,*DLL.parent.glob("*.dll")):private_acl(x)
    with socket.socket() as s:s.bind(("127.0.0.1",0));port=s.getsockname()[1]
    check("v7.0.50" in run([SERVER,"--version"]).stdout)
    log=p/"server.log"
    args=[SERVER,"--dbpath",data,"--bind_ip","127.0.0.1","--port",port,"--wiredTigerCacheSizeGB","0.25","--auth","--tlsMode","requireTLS","--tlsCertificateKeyFile",combined,"--tlsCAFile",ca,"--tlsAllowConnectionsWithoutCertificates","--tlsDisabledProtocols","TLS1_0,TLS1_1","--logpath",log]
    print("Starting isolated MongoDB with TLS",flush=True)
    proc=subprocess.Popen([str(x) for x in args],env=base,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    try:
        end=time.monotonic()+60
        while proc.poll() is None and time.monotonic()<end:
            if log.exists() and "Waiting for connections" in log.read_text(errors="replace"):break
            time.sleep(.1)
        else:raise AssertionError((proc.poll(),log.read_text(errors="replace") if log.exists() else "no log"))
        print("Seeding isolated MongoDB fixture",flush=True)
        check("seeded" in run([SEED,port,ca]).stdout)
        print("Running native connector checks",flush=True)
        env=base|{"TERN_ALLOW_MONGO":"ledger","TERN_MONGO_USER":"tern_smoke_reader","TERN_MONGO_PASSWORD_FILE":str(rp),"TERN_MONGO_CA_FILE":str(ca),"TERN_MONGO_PORT":str(port),"TERN_MONGO_DLL":str(DLL)}
        grant='[permissions]\ndatabase_mongodb="ledger"\n'
        def build(name,body,write=False,delete=False,ok=True):
            src=proj/"main.tern";src.write_text('use std.db\ndb.mongo_open("ledger")\n'+body+'\n')
            (proj/"ternscript.toml").write_text(grant+("database_mongodb_write=true\n" if write else "")+("database_mongodb_delete=true\n" if delete else ""))
            exe=proj/(name+".exe");run([CLI,"build",src,"-o",exe],ok=ok);return exe
        reader=build("read",'print(db.mongo_get_int("scores","probe"))\nprint(db.mongo_get_int("scores","max"))\nprint(db.mongo_exists("scores","missing"))')
        check(run([reader],env=env).stdout.strip().splitlines()==["-9223372036854775808","9223372036854775807","0"])
        for k,v in [("TERN_ALLOW_MONGO","wrong"),("TERN_MONGO_PASSWORD_FILE",str(bp)),("TERN_MONGO_CA_FILE",str(wrongca)),("TERN_MONGO_DLL",str(p/"mongoc-1.0.dll")),("mongodb_uri","bad")]:
            fail(reader,env|{k:v})
        link=PRIVATE/"pwd-link";os.link(rp,link)
        try:fail(reader,env)
        finally:link.unlink()
        for i,key in enumerate(["badint32","badstr","badnull","extraneous","duplicate","oversize"]):
            e=build("bad"+str(i),f'print(db.mongo_get_int("scores",{json.dumps(key)}))')
            fail(e,env)
        body='print(db.mongo_insert_int("scores","nativecas",31))\nprint(db.mongo_update_int("scores","nativecas",31,41))\nprint(db.mongo_get_int("scores","nativecas"))\nprint(db.mongo_delete_int("scores","nativecas",41))\nprint(db.mongo_exists("scores","nativecas"))'
        build("manifestdeny",body,ok=False)
        writer=build("writer",body,write=True,delete=True)
        wenv=env|{"TERN_MONGO_USER":"tern_smoke_writer","TERN_MONGO_PASSWORD_FILE":str(wp),"TERN_ALLOW_MONGO_WRITE":"ledger","TERN_ALLOW_MONGO_DELETE":"ledger"}
        fail(writer,env|{"TERN_ALLOW_MONGO_WRITE":"ledger","TERN_ALLOW_MONGO_DELETE":"ledger"})
        fail(writer,wenv|{"TERN_ALLOW_MONGO_WRITE":"wrong"})
        check(run([writer],env=wenv).stdout.strip().splitlines()==["1","1","41","1","0"])
        print(f"PASS {checks} native Windows MongoDB 7.0.50 TLS/SCRAM, BSON shape, grants and conditional mutations")
    finally:
        if proc.poll() is None:proc.terminate();proc.wait(timeout=15)
