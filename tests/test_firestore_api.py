#!/usr/bin/env python3
"""Actual authenticated native TernWeb + real isolated Firestore emulator.

A loopback relay records requests and injects bounded timeout/malformed responses.
No real Google project, credentials, network, or data are accessed.
"""
import concurrent.futures, http.client, http.server, json, os, pathlib, secrets, socket, subprocess, tempfile, threading, time
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
BASE=pathlib.Path(os.environ.get("TERN_FIRESTORE_TEST_BASE",ROOT.parent/".tern-firestore")).resolve()
JAR=BASE/"cloud-firestore-emulator-v1.19.8.jar"
assert JAR.is_file()
ENV={k:v for k,v in os.environ.items() if not k.startswith(("TERN_FIRESTORE_","TERN_ALLOW_FIRESTORE","TERN_HTTP_","TERN_ALLOW_LISTEN","GOOGLE_","FIREBASE_","GCLOUD_","FIRESTORE_")) and k.lower() not in ("http_proxy","https_proxy","all_proxy","no_proxy")}
if os.environ.get("TERN_HTTP_WAKE_POLL") == "1": ENV["TERN_HTTP_WAKE_POLL"] = "1"
CHECKS=0
def check(condition,detail=None):
    global CHECKS
    assert condition, detail
    CHECKS+=1
def port():
    with socket.socket() as s:s.bind(("127.0.0.1",0));return s.getsockname()[1]
def run(argv,env=ENV,timeout=20):
    return subprocess.run(list(map(str,argv)),env=env,text=True,capture_output=True,timeout=timeout)
def must(argv,env=ENV):
    r=run(argv,env);assert r.returncode==0,(r.stdout,r.stderr);return r.stdout
def stop(proc):
    if proc.poll() is None:proc.terminate()
    try:proc.wait(5)
    except subprocess.TimeoutExpired:proc.kill();proc.wait()
def http_request(p,method,path,token=None,body=None,timeout=6):
    headers={}
    if token is not None:headers["Authorization"]="Bearer "+token
    if body is not None:headers["Content-Type"]="application/json"
    c=http.client.HTTPConnection("127.0.0.1",p,timeout=timeout)
    try:
        c.request(method,path,body=body,headers=headers)
        r=c.getresponse();return r.status,r.read(),r.getheader("WWW-Authenticate")
    finally:c.close()
with tempfile.TemporaryDirectory(prefix="http-fixture.",dir=BASE) as d:
    p=pathlib.Path(d);project="demo-ternscript";up=port();api=port()
    rules=p/"firestore.rules"; rules.write_text("rules_version = '2'; service cloud.firestore { match /databases/{database}/documents { match /{document=**} { allow read, write: if false; } } }")
    base=f"/v1/projects/{project}/databases/(default)/documents/scores"
    source=(ROOT/"examples/firestore_api/main.tern").read_text().replace("8135",str(api))
    manifest=(ROOT/"examples/firestore_api/ternscript.toml").read_text().replace("8135",str(api))
    f=p/"main.tern";m=p/"ternscript.toml";exe=p/"api"
    def verify(code=source,grant=manifest,action="check",extra=(),allow=True):
        f.write_text(code);m.write_text(grant)
        r=run([CLI,action,f,*extra]);check((r.returncode==0)==allow,(r.returncode,r.stdout,r.stderr))
        if not allow:check("TERN-E" in r.stderr,r.stderr)
        return r.stdout
    # Static checks: required grants, all listeners authenticated, transitive fail-stop.
    verify()
    for grant in (manifest.replace("database_firestore_emulator_http_read=true",""),manifest.replace("network_bearer=true",""),manifest.replace("demo-ternscript","demo-other"),manifest.replace(str(api),"8111")):
        verify(grant=grant,allow=False)
    verify(source.replace("serve_routes_auth","serve_routes"),allow=False)
    verify(source+'\nprint(http.serve('+str(api)+',"forbidden",1))\n',allow=False)
    verify(source.replace('return db.firestore_try_get_int("scores","first")','return Ok(db.firestore_get_int("scores","first"))'),allow=False)
    verify(source.replace("fn read_score", 'fn unsafe_read()->Int=db.firestore_get_int("scores","first")\nfn read_score').replace('return db.firestore_try_get_int("scores","first")','return Ok(unsafe_read())'),allow=False)
    verify(source.replace('return db.firestore_try_get_int("scores","first")','db.firestore_open("demo-ternscript")\n        return Ok(1)'),allow=False)
    verify(source+'\ndb.firestore_insert_int("scores","first",1)\n',manifest+"database_firestore_emulator_write=true\n",allow=False)
    verify(source.replace('db.firestore_try_get_int("scores","first")','db.firestore_try_get_int("scores",id)'),allow=False)
    verify(extra=("--target","wasm"),allow=False)
    verify(source.replace('db.firestore_try_get_int("scores","first")','db.firestore_cloud_get_int("scores","first")'),allow=False)
    verify(source.replace('if id==1 {return db.firestore_try_get_int("scores","first")}','if id==1 {return Ok(db.firestore_try_get_int("scores","first"))}'),allow=False)
    contracts=json.loads(verify(action="contracts"));check(contracts["endpoints"][0]["authentication"]=="bearer")
    ctx=json.loads(verify(action="context"));check("database.firestore.emulator" in ctx["effects"]["required"] and "network.auth" in ctx["effects"]["required"])
    verify(action="build",extra=("--profile","size","-o",str(exe)))
    check(exe.stat().st_size<2_000_000,exe.stat().st_size)
    # This profile must not incidentally link other DBs.
    symbols=must(["ldd",exe])
    check(not any(n in symbols for n in ("libpq","libmariadb","libmongoc","libbson","libcurl")))
    private=p/"private";private.mkdir(mode=0o700)
    token=secrets.token_hex(32);key=private/"token";key.write_text(token+"\n");key.chmod(0o600)
    check(token.encode() not in exe.read_bytes())
    with (p/"emulator.log").open("w") as log:
        emulator=subprocess.Popen(["java","-Xmx512m","-XX:ActiveProcessorCount=2","-Dio.netty.eventLoopThreads=2","-jar",str(JAR),"--host","127.0.0.1","--port",str(up),"--project_id",project,"--single_project_mode","true","--single_project_mode_error","true","--rules",str(rules)],env=ENV,stdout=log,stderr=subprocess.STDOUT)
        try:
            end=time.monotonic()+60
            while True:
                if emulator.poll() is not None or time.monotonic()>end:raise RuntimeError((p/"emulator.log").read_text()[-3000:])
                try:
                    if http_request(up,"GET",base+"/first","owner")[0]==404:break
                except (OSError,TimeoutError):pass
                time.sleep(.2)
            check(http_request(up,"GET",base+"/first")[0]==403)
            for name,value in (("first",{"integerValue":str(-2**63)}),("zero",{"integerValue":"0"}),("max",{"integerValue":str(2**63-1)}),("invalid",{"stringValue":"not integer"})):
                check(http_request(up,"POST",base+"?documentId="+name,"owner",json.dumps({"fields":{"value":value}}))[0]==200)
            records=[];lock=threading.Lock()
            class Relay(http.server.BaseHTTPRequestHandler):
                def log_message(self,*args):pass
                def do_GET(self):
                    with lock:records.append((self.path,self.headers.get("Authorization")))
                    if self.path.endswith("/slow"):time.sleep(3.6)
                    try:
                        status,data,_=http_request(up,"GET",self.path,"owner")
                        self.send_response(status);self.send_header("Content-Type","application/json");self.send_header("Content-Length",str(len(data)));self.end_headers();self.wfile.write(data)
                    except (OSError,TimeoutError):pass
            relay=http.server.ThreadingHTTPServer(("127.0.0.1",0),Relay)
            thread=threading.Thread(target=relay.serve_forever,daemon=True);thread.start()
            try:
                env=ENV|{"TERN_FIRESTORE_EMULATOR":"1","TERN_ALLOW_FIRESTORE_EMULATOR":project,"TERN_FIRESTORE_PORT":str(relay.server_port),"TERN_ALLOW_LISTEN":f"127.0.0.1:{api}","TERN_HTTP_BEARER_FILE":str(key),"TERN_HTTP_WORKERS":"4","TERN_HTTP_ACCESS_LOG":"1"}
                r=run([exe],{k:v for k,v in env.items() if k!="TERN_HTTP_BEARER_FILE"})
                check(r.returncode==0 and r.stdout=="77\n" and "listening" not in r.stderr)
                check(len(records)==0)
                proc=subprocess.Popen([exe],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
                try:
                    line=proc.stderr.readline();check("listening" in line and "workers 4" in line,line)
                    for bad in (None,"invalid",token+"x"):
                        status,data,challenge=http_request(api,"GET","/scores/1",bad)
                        check((status,data,challenge)==(401,b"","Bearer"))
                    check(len(records)==0,records)
                    def read(i,want):
                        status,data,_=http_request(api,"GET","/scores/"+str(i),token)
                        check(status==200 and json.loads(data)==want,(status,data,want))
                        check(token.encode() not in data)
                    read(1,{"ok":-2**63});read(2,{"err":1});read(3,{"err":2});read(5,{"ok":0});read(6,{"ok":2**63-1})
                    start=time.monotonic();read(4,{"err":2});elapsed=time.monotonic()-start
                    check(2.5<=elapsed<5.0,elapsed)
                    read(1,{"ok":-2**63})
                    check(proc.poll() is None)
                    before=len(records);read(99,{"err":1});check(len(records)==before)
                    check(http_request(api,"DELETE","/scores/1",token)[0]==405)
                    check(len(records)==before)
                    # Multiple accepted connections dispatch on original thread;
                    # all still use the initialized thread-local driver.
                    def parallel(i):
                        status,data,_=http_request(api,"GET",f"/scores/{i}",token)
                        return status,json.loads(data)
                    with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
                        got=list(pool.map(parallel,[1,2,3,5,6]*4))
                    expected=[(200,{"ok":-2**63}),(200,{"err":1}),(200,{"err":2}),(200,{"ok":0}),(200,{"ok":2**63-1})]*4
                    check(got==expected,got)
                    check(len(records)==before+20 and all(auth=="Bearer owner" for _,auth in records))
                    check(proc.poll() is None)
                    print(f"Native binary {exe.stat().st_size} bytes; {len(records)} emulator relay requests; timeout {elapsed:.2f}s; 20 concurrent-request results correct")
                finally:
                    stop(proc);out,err=proc.communicate();check(token not in out+err and "Bearer owner" not in out+err)
            finally:
                relay.shutdown();relay.server_close();thread.join()
        finally:stop(emulator)
print(f"{CHECKS} authenticated native Firestore API checks PASS")
