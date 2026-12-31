#!/usr/bin/env python3
"""Native compiler/runtime cloud config tests. NO authenticated live requests.
Actual HTTPS transport tested separately with cfg(test) local fixtures.
"""
import base64,json,os,pathlib,subprocess,tempfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
baseenv={k:v for k,v in os.environ.items() if not k.startswith(("OPENSSL_","SSL_","TERN_FIRESTORE_","TERN_ALLOW_FIRESTORE")) and k not in ("SSLKEYLOGFILE","CURL_CA_BUNDLE","CURL_SSL_BACKEND")}
project="tern-local-test";grant='[permissions]\ndatabase_firestore_cloud="tern-local-test"\ndatabase_firestore_cloud_auth="firebase_id"\n'
writer=grant+'database_firestore_cloud_write=true\n'
code='use std.db\ndb.firestore_cloud_open("tern-local-test","firebase_id")\n'
read=code+'print(db.firestore_cloud_get_int("scores","probe"))\n'
insert=code+'print(db.firestore_cloud_insert_int("scores","probe",31))\n'
checks=0
def check(v,detail=None):
    global checks
    assert v,detail;checks+=1
def run(args,e=baseenv):return subprocess.run(list(map(str,args)),env=e,text=True,capture_output=True,timeout=25)
def fails(r):
    check(r.returncode==72 and "TERN-R0306" in r.stderr,(r.returncode,r.stdout,r.stderr))
    check("eyJhbGci" not in r.stderr and "synthetic-cloud" not in r.stderr and str(p) not in r.stderr,r.stderr)
def deny(r):check(r.returncode!=0 and "TERN-E" in r.stderr,(r.returncode,r.stderr))
with tempfile.TemporaryDirectory(prefix="tern-firestore-cloud.",dir=ROOT.parent) as d:
    p=pathlib.Path(d);p.chmod(0o700);src=p/"project";src.mkdir()
    token=p/"token";token.write_text("eyJhbGciOiJSUzI1NiIsImtpZCI6InN5bnRoZXRpYy1maXh0dXJlLWtleSIsInR5cCI6IkpXVCJ9.eyJpc3MiOiJodHRwczovL3NlY3VyZXRva2VuLmdvb2dsZS5jb20vdGVybi1sb2NhbC10ZXN0IiwiYXVkIjoidGVybi1sb2NhbC10ZXN0Iiwic3ViIjoic3ludGhldGljLXVzZXIiLCJpYXQiOjE3MDAwMDAwMDAsImF1dGhfdGltZSI6MTcwMDAwMDAwMCwiZXhwIjoyMjAwMDAwMDAwfQ.c2lnbmF0dXJl\n");token.chmod(0o600)
    env=baseenv|{"TERN_FIRESTORE_CLOUD":"1","TERN_ALLOW_FIRESTORE_CLOUD":project,"TERN_FIRESTORE_CLOUD_AUTH":"firebase_id","TERN_FIRESTORE_TOKEN_FILE":str(token)}
    def test(c,m=grant,e=env,action="run",extra=()):
        f=src/"main.tern";f.write_text(c);(src/"ternscript.toml").write_text(m)
        return run([CLI,action,f,*extra],e)
    # Valid configuration deliberately only opens; no Google request.
    r=test(code);check(r.returncode==0 and not r.stdout,r)
    for key,v in [("TERN_FIRESTORE_CLOUD","0"),("TERN_ALLOW_FIRESTORE_CLOUD","other-project"),("TERN_FIRESTORE_CLOUD_AUTH","iam_oauth"),("TERN_FIRESTORE_CLOUD_AUTH","auto"),("TERN_FIRESTORE_TOKEN_FILE","relative-path"),("SSLKEYLOGFILE",str(p/"forbidden.log")),("SSL_CERT_FILE",str(p/"ca")),("OPENSSL_CONF",str(p/"conf")),("CURL_CA_BUNDLE",str(p/"bundle"))]:
        fails(test(code,e=env|{key:v}))
    for key in env.keys()-baseenv.keys():fails(test(code,e={a:b for a,b in env.items() if a!=key}))
    for bad in ["owner","OWNER","abc","abc.def","abc.def.ghi\nsecond","abc.def.ghi\r\nX-Bad: injected","abc.def.ghi=","abc.def.ghi\0"]:
        token.write_bytes(bad.encode());fails(test(code))
    def jwt(h,p):
        enc=lambda o:base64.urlsafe_b64encode(json.dumps(o,separators=(",",":")).encode()).decode().rstrip("=")
        return enc(h)+"."+enc(p)+".c2lnbmF0dXJl"
    hdr={"alg":"RS256","kid":"synthetic-fixture-key"}
    claims={"iss":"https://securetoken.google.com/tern-local-test","aud":project,"sub":"synthetic-user","iat":1700000000,"auth_time":1700000000,"exp":2200000000}
    for h,v in [({"alg":"none","kid":"fake"},claims),({"alg":"RS256"},claims),(hdr,claims|{"aud":"other-project"}),(hdr,claims|{"iss":"https://securetoken.google.com/other-project"}),(hdr,claims|{"exp":1}),(hdr,claims|{"iat":4102444800}),(hdr,claims|{"sub":""}),(hdr,claims|{"auth_time":4102444800})]:
        token.write_text(jwt(h,v));fails(test(code))
    token.write_text(jwt(hdr,claims))
    fails(test(code.replace("firebase_id","iam_oauth"),grant.replace("firebase_id","iam_oauth"),e=env|{"TERN_FIRESTORE_CLOUD_AUTH":"iam_oauth"}))
    token.write_text("eyJhbGciOiJSUzI1NiIsImtpZCI6InN5bnRoZXRpYy1maXh0dXJlLWtleSIsInR5cCI6IkpXVCJ9.eyJpc3MiOiJodHRwczovL3NlY3VyZXRva2VuLmdvb2dsZS5jb20vdGVybi1sb2NhbC10ZXN0IiwiYXVkIjoidGVybi1sb2NhbC10ZXN0Iiwic3ViIjoic3ludGhldGljLXVzZXIiLCJpYXQiOjE3MDAwMDAwMDAsImF1dGhfdGltZSI6MTcwMDAwMDAwMCwiZXhwIjoyMjAwMDAwMDAwfQ.c2lnbmF0dXJl");token.chmod(0o600)
    token.chmod(0o644);fails(test(code));token.chmod(0o600)
    p.chmod(0o755);fails(test(code));p.chmod(0o700)
    link=p/"link";link.symlink_to(token);fails(test(code,e=env|{"TERN_FIRESTORE_TOKEN_FILE":str(link)}));link.unlink()
    os.link(token,link);fails(test(code));link.unlink()
    # Static scopes/auth must match. All negative runtime tests fail before I/O.
    for m in ("","[permissions]\ndatabase_firestore_emulator=\"demo-ternscript\"\n",grant.replace("tern-local-test","other-project"),grant.replace("firebase_id","iam_oauth"),grant.split("database_firestore_cloud_auth")[0],grant.replace("firebase_id","auto")):
        deny(test(code,m,action="check"))
    for c in ['use std.db\nlet a="firebase_id"\ndb.firestore_cloud_open("tern-local-test",a)','use std.db\ndb.firestore_cloud_open("demo-ternscript","firebase_id")','use std.db\ndb.firestore_cloud_open("tern-local-test","owner")','use std.db\ndb.firestore_cloud_open("https://firestore.googleapis.com","firebase_id")',code+'print(db.firestore_cloud_get_int("scores","x/y"))',code+'print(db.firestore_cloud_get_int("scores","'+'x'*64+'"))',code+'db.firestore_open("demo-ternscript")',code+'print(db.firestore_get_int("scores","probe"))',code+'db.mongo_open("ledger")',code+'print(db.query("SELECT 1"))','use std.db\nprint(db.firestore_cloud_exists("scores","probe"))']:
        deny(test(c,grant+'database_firestore_emulator="demo-ternscript"\ndatabase_mongodb="ledger"\ndatabase_memory=true\n',action="check"))
    deny(test(read,action="check",extra=("--target","wasm")))
    deny(test(insert,action="check"))
    fails(test(insert,writer))  # valid static manifest, missing runtime write grant
    fails(test(insert,writer,e=env|{"TERN_ALLOW_FIRESTORE_CLOUD_WRITE":"other-project"}))
    delete=code+'print(db.firestore_cloud_delete_int("scores","probe",31))\n'
    deny(test(delete,writer,action="check"))
    delgrant=writer+'database_firestore_cloud_delete=true\n'
    fails(test(delete,delgrant,e=env|{"TERN_ALLOW_FIRESTORE_CLOUD_WRITE":project}))
    fails(test(delete,delgrant,e=env|{"TERN_ALLOW_FIRESTORE_CLOUD_WRITE":project,"TERN_ALLOW_FIRESTORE_CLOUD_DELETE":"other-project"}))
    for c,m in [(code+'print(db.firestore_cloud_update_int("scores","probe",31,32))\n',writer),
                (delete,delgrant),(code+'print(db.firestore_cloud_insert_bool("scores","flag",true))\nprint(db.firestore_cloud_get_bool("scores","flag"))\n',writer)]:
        # Build only: never execute an authorized cloud operation.
        r=test(c,m,action="build",extra=("--profile","size","-o",str(p/"mutation")));check(r.returncode==0,r)
    r=test(delete,delgrant,action="context");check(r.returncode==0,r)
    check("database.firestore.cloud.delete" in json.loads(r.stdout)["effects"]["required"])

    fails(test(code+'db.firestore_cloud_open("tern-local-test","firebase_id")'))
    # Build real user-facing app without ever executing cloud read/write.
    app=p/"app"
    r=test(read,action="build",extra=("--profile","size","-o",str(app)));check(r.returncode==0,r)
    binary=app.read_bytes();check(b"https://firestore.googleapis.com" in binary and b"TERN_CLOUD_TLS_TEST" not in binary and b"TERN_TEST_TLS12_PORT" not in binary)
    check(b"eyJhbGci" not in binary)
    r=run(["ldd",app]);check(r.returncode==0 and "libcurl" not in r.stdout,r)
    size=app.stat().st_size
    r=test(insert,writer,action="context");check(r.returncode==0,r)
    eff=json.loads(r.stdout)["effects"];check("database.firestore.cloud.write" in eff["required"] and eff["database_firestore_cloud"]==[project] and eff["database_firestore_cloud_auth"]==["firebase_id"],eff)
    token.write_text("ya29.synthetic-cloud-token_1")
    m=grant.replace("firebase_id","iam_oauth")
    r=test(code.replace("firebase_id","iam_oauth"),m,e=env|{"TERN_FIRESTORE_CLOUD_AUTH":"iam_oauth","FIRESTORE_EMULATOR_HOST":"127.0.0.1:9","GOOGLE_APPLICATION_CREDENTIALS":str(p/"never-read")});check(r.returncode==0,r)
print(f"Firestore cloud: {checks} native compile/config/secret denial and fixed endpoint/link checks passed; cloud application {size} bytes. No live Google requests.")
