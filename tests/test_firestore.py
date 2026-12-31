#!/usr/bin/env python3
"""Real pinned Firestore emulator and independent adversarial local HTTP fixtures."""
import contextlib,http.server,json,os,pathlib,socket,subprocess,tempfile,threading,time,urllib.request,urllib.error
ROOT=pathlib.Path(__file__).resolve().parents[1];CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
BASE=pathlib.Path(os.environ.get("TERN_FIRESTORE_TEST_BASE",ROOT.parent/".tern-firestore")).resolve();jar=BASE/"cloud-firestore-emulator-v1.19.8.jar"
assert jar.is_file()
env0={k:v for k,v in os.environ.items() if not k.startswith(("TERN_FIRESTORE_","TERN_ALLOW_FIRESTORE","GOOGLE_","FIREBASE_","GCLOUD_","FIRESTORE_")) and k.lower() not in ("http_proxy","https_proxy","all_proxy","no_proxy")}
grant='[permissions]\ndatabase_firestore_emulator="demo-ternscript"\n';write_grant=grant+'database_firestore_emulator_write=true\n';delete_grant=write_grant+'database_firestore_emulator_delete=true\n'
example=(ROOT/"examples/firestore/main.tern").read_text();write_example=(ROOT/"examples/firestore_write/main.tern").read_text()
checks=0
def check(ok,detail=None):
    global checks
    assert ok,detail
    checks+=1
def run(args,e=env0,timeout=20):return subprocess.run(list(map(str,args)),env=e,text=True,capture_output=True,timeout=timeout)
def must(args,e=env0):
    r=run(args,e);assert r.returncode==0,(r.stdout,r.stderr);return r.stdout
def port():
    with socket.socket() as s:s.bind(("127.0.0.1",0));return s.getsockname()[1]
def fails(r):
    check(r.returncode==72 and "TERN-R0306" in r.stderr,(r.returncode,r.stdout,r.stderr))
    check("Bearer owner" not in r.stderr and str(p) not in r.stderr,r.stderr)
def deny(r):check(r.returncode!=0 and "TERN-E" in r.stderr,(r.returncode,r.stderr))
def op(name,key,val=None,col="scores",project="demo-ternscript"):
    return "use std.db\ndb.firestore_open("+json.dumps(project)+")\nprint(db."+name+"("+json.dumps(col)+","+json.dumps(key)+("" if val is None else ","+str(val))+"))\n"
def doc(v):return {"fields":{"value":{"integerValue":str(v)}}}
with tempfile.TemporaryDirectory(prefix="fixture.",dir=BASE) as d:
    p=pathlib.Path(d);proj=p/"project";proj.mkdir()
    rules=p/"firestore.rules";rules.write_text("rules_version = '2'; service cloud.firestore { match /databases/{database}/documents { match /{document=**} { allow read, write: if false; } } }\n")
    listen=port();project="demo-ternscript";url=f"http://127.0.0.1:{listen}/v1/projects/{project}/databases/(default)/documents"
    env=env0|{"TERN_FIRESTORE_EMULATOR":"1","TERN_ALLOW_FIRESTORE_EMULATOR":project,"TERN_FIRESTORE_PORT":str(listen)}
    writer=env|{"TERN_ALLOW_FIRESTORE_WRITE":project};deleter=writer|{"TERN_ALLOW_FIRESTORE_DELETE":project}
    def request(method,path,data=None,admin=True):
        heads={"Content-Type":"application/json"}
        if admin:heads["Authorization"]="Bearer owner"
        q=urllib.request.Request(url+path,None if data is None else json.dumps(data).encode(),heads,method=method)
        try:
            with urllib.request.urlopen(q,timeout=4) as r:return r.status,json.load(r)
        except urllib.error.HTTPError as e:return e.code,json.load(e)
    def test(code,m=grant,e=env,action="run",extra=()):
        f=proj/"main.tern";f.write_text(code);(proj/"ternscript.toml").write_text(m)
        return run([CLI,action,f,*extra],e)
    with (p/"server.log").open("w") as log:
        proc=subprocess.Popen(["java","-Xmx512m","-XX:ActiveProcessorCount=2","-Dio.netty.eventLoopThreads=2","-jar",str(jar),"--host","127.0.0.1","--port",str(listen),"--project_id",project,"--single_project_mode","true","--single_project_mode_error","true","--rules",str(rules)],env=env0,stdout=log,stderr=subprocess.STDOUT)
        try:
            end=time.monotonic()+60
            while True:
                if proc.poll() is not None or time.monotonic()>end:raise RuntimeError((p/"server.log").read_text()[-3000:])
                try:
                    if request("GET","/scores/probe")[0]==404:break
                except (urllib.error.URLError,TimeoutError,ConnectionResetError):pass
                time.sleep(.2)
            check(request("POST","/scores?documentId=denied",doc(1),admin=False)[0]==403)
            check(request("GET","/scores/probe",admin=False)[0]==403)
            for key,value in (("probe",-(2**63)),("max",2**63-1),("zero",0)):
                check(request("POST","/scores?documentId="+key,doc(value))[0]==200)
            for key,value in (("badstr",{"fields":{"value":{"stringValue":"42"}}}),
                              ("badnull",{"fields":{"value":{"nullValue":None}}}),
                              ("extraneous",{"fields":{"value":{"integerValue":"1"},"extra":{"integerValue":"2"}}}),
                              ("novalue",{"fields":{"other":{"integerValue":"1"}}}),
                              ("oversize",{"fields":{"value":{"integerValue":"1"},"extra":{"stringValue":"x"*9000}}})):
                check(request("POST","/scores?documentId="+key,value)[0]==200)
            r=test(example);check(r.returncode==0 and r.stdout=="-9223372036854775808\n0\n",r)
            for key,want in (("probe",str(-(2**63))),("max",str(2**63-1)),("zero","0")):
                r=test(op("firestore_get_int",key));check(r.returncode==0 and r.stdout==want+"\n",r)
                r=test(op("firestore_exists",key));check(r.returncode==0 and r.stdout=="1\n",r)
            for key in ("badstr","badnull","extraneous","novalue","oversize"):
                fails(test(op("firestore_get_int",key)));fails(test(op("firestore_exists",key)))
            fails(test(op("firestore_get_int","missing")))
            r=test(op("firestore_exists","missing"));check(r.returncode==0 and r.stdout=="0\n",r)
            code=op("firestore_insert_int","forbidden",1)
            deny(test(code,e=writer,action="check"))
            for e in (env,writer|{"TERN_ALLOW_FIRESTORE_WRITE":"demo-other"}):
                fails(test(code,write_grant,e=e))
            check(request("GET","/scores/forbidden")[0]==404)
            r=test(write_example,write_grant,e=writer);check(r.returncode==0 and r.stdout=="1\n31\n",r)
            check(request("GET","/scores/newrecord")[1]["fields"]==doc(31)["fields"])
            fails(test(op("firestore_insert_int","newrecord",99),write_grant,e=writer))
            check(request("GET","/scores/newrecord")[1]["fields"]==doc(31)["fields"])
            r=test(op("firestore_insert_int","negative","-9223372036854775807 - 1"),write_grant,e=writer);check(r.returncode==0 and r.stdout=="1\n",r)
            check(request("GET","/scores/negative")[1]["fields"]==doc(-(2**63))["fields"])
            def multi(name,key,*args):
                return 'use std.db\ndb.firestore_open("demo-ternscript")\nprint(db.'+name+'("scores",'+json.dumps(key)+('' if not args else ','+','.join(str(v) for v in args))+'))\n'
            def out(c,want,m=grant,e=env):
                r=test(c,m,e=e);check(r.returncode==0 and r.stdout==str(want)+"\n",r)
            out(multi("firestore_insert_int","casrecord",17),1,write_grant,writer)
            out(multi("firestore_update_int","casrecord",18,19),0,write_grant,writer)
            check(request("GET","/scores/casrecord")[1]["fields"]==doc(17)["fields"])
            out(multi("firestore_update_int","casrecord",17,19),1,write_grant,writer)
            out(multi("firestore_update_int","casrecord",19,19),1,write_grant,writer)
            check(request("GET","/scores/casrecord")[1]["fields"]==doc(19)["fields"])
            out(multi("firestore_update_int","missing",1,2),0,write_grant,writer)
            for badkey in ("badstr","extraneous","novalue"):
                fails(test(multi("firestore_update_int",badkey,1,99),write_grant,e=writer))
                fails(test(multi("firestore_delete_int",badkey,1),delete_grant,e=deleter))
            deny(test(multi("firestore_update_int","casrecord",19,20),action="check"))
            fails(test(multi("firestore_update_int","casrecord",19,20),write_grant))
            delete=multi("firestore_delete_int","casrecord",19)
            deny(test(delete,write_grant,e=deleter,action="check"))
            fails(test(delete,delete_grant,e=writer))
            fails(test(delete,delete_grant,e=deleter|{"TERN_ALLOW_FIRESTORE_DELETE":"demo-other"}))
            out(multi("firestore_delete_int","casrecord",18),0,delete_grant,deleter)
            check(request("GET","/scores/casrecord")[1]["fields"]==doc(19)["fields"])
            out(delete,1,delete_grant,deleter)
            check(request("GET","/scores/casrecord")[0]==404)
            out(delete,0,delete_grant,deleter)
            check(request("GET","/scores/newrecord")[1]["fields"]==doc(31)["fields"])
            out(multi("firestore_insert_bool","flag","true"),1,write_grant,writer)
            out(multi("firestore_get_bool","flag"),"true")
            out(multi("firestore_exists","flag"),1)
            fails(test(multi("firestore_get_int","flag")));fails(test(multi("firestore_get_bool","probe")))
            out(multi("firestore_update_int","flag",1,2),0,write_grant,writer)
            out(multi("firestore_update_bool","flag","false","true"),0,write_grant,writer)
            out(multi("firestore_update_bool","flag","true","false"),1,write_grant,writer)
            out(multi("firestore_get_bool","flag"),"false")
            out(multi("firestore_delete_bool","flag","true"),0,delete_grant,deleter)
            deny(test(multi("firestore_delete_bool","flag","false"),write_grant,e=deleter,action="check"))
            out(multi("firestore_delete_bool","flag","false"),1,delete_grant,deleter)
            out(multi("firestore_exists","flag"),0)
            deny(test(multi("firestore_insert_bool","flag",1),write_grant,e=writer,action="check"))
            r=test((ROOT/"examples/firestore_mutation/main.tern").read_text(),delete_grant,e=deleter)
            check(r.returncode==0 and r.stdout=="1\n1\n20\n1\n1\ntrue\n1\n1\n",r)
            out(multi("firestore_exists","casdemo"),0);out(multi("firestore_exists","flagdemo"),0)
            r=test(delete,delete_grant,e=deleter,action="context");check(r.returncode==0,r)
            eff=json.loads(r.stdout)["effects"];check("database.firestore.emulator.delete" in eff["required"] and "database.firestore.emulator.write" in eff["required"],eff)
            # Real emulator race: relay only this isolated test program's
            # loopback request. On PATCH/DELETE, perform a competing
            # admin update after the connector's GET and before forwarding
            # its exact updateTime precondition. Verify it is rejected.
            check(request("POST","/scores?documentId=race",doc(21))[0]==200)
            class Race(http.server.BaseHTTPRequestHandler):
                def log_message(self,*a):pass
                def do_GET(self):self.relay()
                def do_POST(self):self.relay()
                def relay(self):
                    suffix=self.path.split("/documents",1)[1]
                    payload=None
                    if self.command=="POST":
                        payload=json.loads(self.rfile.read(int(self.headers["Content-Length"])))
                        assert suffix==":commit" and len(payload["writes"])==1
                        w=payload["writes"][0]
                        assert "updateTime" in w["currentDocument"]
                        status,_=request("PATCH","/scores/race",doc(99 if "update" in w else 100));assert status==200
                    status,data=request(self.command,suffix,payload)
                    self.server.seen.append((self.command,status))
                    raw=json.dumps(data).encode();self.send_response(status);self.send_header("Content-Type","application/json");self.send_header("Content-Length",str(len(raw)));self.end_headers();self.wfile.write(raw)
            with http.server.ThreadingHTTPServer(("127.0.0.1",0),Race) as relay:
                relay.daemon_threads=True;relay.seen=[];t=threading.Thread(target=relay.serve_forever,daemon=True);t.start()
                try:
                    race_env=deleter|{"TERN_FIRESTORE_PORT":str(relay.server_port)}
                    out(multi("firestore_update_int","race",21,22),0,delete_grant,race_env)
                    check(request("GET","/scores/race")[1]["fields"]==doc(99)["fields"])
                    out(multi("firestore_delete_int","race",99),0,delete_grant,race_env)
                    check(request("GET","/scores/race")[1]["fields"]==doc(100)["fields"])
                    check(relay.seen[0]==("GET",200) and relay.seen[1][0]=="POST" and relay.seen[1][1] in (400,412) and relay.seen[2]==("GET",200) and relay.seen[3][0]=="POST" and relay.seen[3][1] in (400,412),relay.seen)
                finally:relay.shutdown();t.join(5)
            for k,v in [("TERN_FIRESTORE_EMULATOR","0"),("TERN_ALLOW_FIRESTORE_EMULATOR","demo-other"),("TERN_FIRESTORE_PORT","0"),("TERN_FIRESTORE_PORT","08080"),("TERN_FIRESTORE_PORT","8080/path"),("TERN_FIRESTORE_PORT","https://firestore.googleapis.com")]:
                fails(test(example,e=env|{k:v}))
            for k in ("TERN_FIRESTORE_EMULATOR","TERN_ALLOW_FIRESTORE_EMULATOR","TERN_FIRESTORE_PORT"):
                fails(test(example,e={a:b for a,b in env.items() if a!=k}))
            for m in ("","[permissions]\ndatabase_memory=true\n","[permissions]\ndatabase_mongodb=\"demo-ternscript\"\n","[permissions]\ndatabase_firestore_emulator=\"demo-other\"\n","[permissions]\ndatabase_firestore_emulator=\"production\"\n"):
                deny(test(example,m,action="check"))
            for code in ['use std.db\nlet x="demo-ternscript"\ndb.firestore_open(x)','use std.db\ndb.firestore_open("demo-ternscript")\nlet key="probe"\nprint(db.firestore_get_int("scores",key))',op("firestore_get_int","x/other"),op("firestore_get_int","x",col="scores?x"),op("firestore_get_int","x"*64),op("firestore_get_int","x",project="production"),'use std.db\nprint(db.firestore_get_int("scores","probe"))',example+'\nprint(db.query("SELECT 1"))',example+'\ndb.mongo_open("ledger")',example+'\ndb.pg_open("ledger")',example+'\ndb.redis_open("ledger")',example+'\ndb.maria_open("ledger")','use std.http\n'+example+'\nprint(http.serve(8888,"x",1))','use std.text\n'+example+'\nlet t=text.new("x")']:
                deny(test(code,grant+'database_memory=true\ndatabase_mongodb="ledger"\ndatabase_redis="ledger"\ndatabase_postgres="ledger"\ndatabase_mariadb="ledger"\nnetwork_listen=["127.0.0.1:8888"]\n',action="check"))
            deny(test(example,action="check",extra=("--target","wasm")))
            fails(test('use std.db\nprint(db.firestore_get_int("scores","probe"))\ndb.firestore_open("demo-ternscript")'))
            fails(test('use std.db\ndb.firestore_open("demo-ternscript")\ndb.firestore_open("demo-ternscript")'))
            r=test(write_example,write_grant,action="context");check(r.returncode==0,r)
            eff=json.loads(r.stdout)["effects"];check("database.firestore.emulator.write" in eff["required"] and eff["database_firestore_emulator"]==[project],eff)
            app=p/"app";r=test(example,action="build",extra=("--profile","size","-o",str(app)));check(r.returncode==0,r)
            r=run([app],env);check(r.returncode==0 and r.stdout=="-9223372036854775808\n0\n",r)
            check("libcurl" not in must(["ldd",app]));size=app.stat().st_size
            # With all ambient proxy variables pointing at a local trap,
            # still connect directly to the intended emulator only.
            trapport=port()
            proxy=f"http://127.0.0.1:{trapport}"
            r=run([app],env|{"http_proxy":proxy,"HTTP_PROXY":proxy,"ALL_PROXY":proxy,"all_proxy":proxy,"NO_PROXY":"","no_proxy":""})
            check(r.returncode==0 and r.stdout=="-9223372036854775808\n0\n",r)
            # Ambient Firebase production configuration must not cause
            # ADC lookup, alternate endpoint, or live fallback.
            r=run([app],env|{"FIRESTORE_EMULATOR_HOST":"firestore.googleapis.com:443",
                "GOOGLE_APPLICATION_CREDENTIALS":str(p/"nonexistent-credentials.json"),
                "GOOGLE_CLOUD_PROJECT":"production","FIREBASE_CONFIG":"production"})
            check(r.returncode==0 and r.stdout=="-9223372036854775808\n0\n",r)
        finally:
            proc.terminate()
            try:proc.wait(timeout=10)
            except subprocess.TimeoutExpired:proc.kill();proc.wait()
    # Build once, then exercise forged responses and deadlines against an
    # isolated local HTTP fixture rather than relying on emulator behavior.
    single=p/"single";r=test(op("firestore_get_int","probe"),action="build",extra=("--profile","size","-o",str(single)));check(r.returncode==0,r)
    exists=p/"exists";r=test(op("firestore_exists","probe"),action="build",extra=("--profile","size","-o",str(exists)));check(r.returncode==0,r)
    insert=p/"insert";r=test(op("firestore_insert_int","probe",31),write_grant,action="build",extra=("--profile","size","-o",str(insert)));check(r.returncode==0,r)
    good={"name":"projects/demo-ternscript/databases/(default)/documents/scores/probe","fields":{"value":{"integerValue":"31"}},"createTime":"2026-01-01T00:00:00Z","updateTime":"2026-01-01T00:00:00.123456Z"}
    encoded=json.dumps(good).encode()
    missing={"error":{"code":404,"message":"missing","status":"NOT_FOUND"}}
    class Fixture(http.server.BaseHTTPRequestHandler):
        def log_message(self,*a):pass
        def do_GET(self):self.reply()
        def do_POST(self):
            self.rfile.read(int(self.headers.get("Content-Length","0")));self.reply()
        def reply(self):
            self.server.requests.append((self.command,self.path,self.headers.get("Authorization")))
            status,body,ctype,extra,stall=self.server.response
            if stall:time.sleep(stall)
            try:
                self.send_response(status);self.send_header("Content-Type",ctype)
                for k,v in extra:self.send_header(k,v)
                chunked=any(k.lower()=="transfer-encoding" for k,v in extra)
                if not chunked:self.send_header("Content-Length",str(len(body)))
                self.end_headers()
                if chunked:
                    for i in range(0,len(body),1024):
                        chunk=body[i:i+1024];self.wfile.write(f"{len(chunk):x}\r\n".encode()+chunk+b"\r\n")
                    self.wfile.write(b"0\r\n\r\n")
                else:self.wfile.write(body)
            except (BrokenPipeError,ConnectionResetError):pass
    with http.server.ThreadingHTTPServer(("127.0.0.1",0),Fixture) as fixture:
        fixture.daemon_threads=True;fixture.requests=[];fixture.response=(200,encoded,"application/json",[],0)
        thread=threading.Thread(target=fixture.serve_forever,daemon=True);thread.start()
        e=env|{"TERN_FIRESTORE_PORT":str(fixture.server_port)}
        w=e|{"TERN_ALLOW_FIRESTORE_WRITE":project}
        def fake(binary=single,status=200,data=encoded,ctype="application/json",extra=(),stall=0,write=False):
            fixture.response=(status,data,ctype,extra,stall)
            return run([binary],w if write else e,timeout=6)
        try:
            r=fake();check(r.returncode==0 and r.stdout=="31\n",r)
            check(fixture.requests[-1]==("GET","/v1/projects/demo-ternscript/databases/(default)/documents/scores/probe","Bearer owner"))
            r=fake(exists,404,json.dumps(missing).encode());check(r.returncode==0 and r.stdout=="0\n",r)
            r=fake(insert,write=True);check(r.returncode==0 and r.stdout=="1\n",r)
            check(fixture.requests[-1]==("POST","/v1/projects/demo-ternscript/databases/(default)/documents/scores?documentId=probe","Bearer owner"))
            for v in ({**good,"name":"projects/demo-other/databases/(default)/documents/scores/probe"},{**good,"fields":{"value":{"integerValue":"031"}}},{**good,"fields":{"value":{"integerValue":"+31"}}},{**good,"fields":{"value":{"integerValue":"-0"}}},{**good,"fields":{"value":{"integerValue":31}}},{**good,"fields":{"value":{"integerValue":"9223372036854775808"}}},{**good,"fields":{"value":{"integerValue":"31"},"extra":{"integerValue":"2"}}},{**good,"n":9},{**good,"updateTime":"bad"},{**good,"fields":{"value":{"integerValue":"31","stringValue":"x"}}}):
                fails(fake(data=json.dumps(v).encode()))
            for data in (b"not JSON",encoded+b"xyz",encoded.replace(b'"integerValue": "31"',b'"integerValue": "31", "integerValue": "32"'),b" "*9000+encoded):
                fails(fake(data=data))
            fails(fake(exists,404,b"{}"));fails(fake(exists,404,json.dumps({"error":{"code":404,"message":"x","status":"OTHER"}}).encode()))
            for status in (201,204,403,409,429,500):fails(fake(status=status))
            fails(fake(data=encoded+b" "*9000,extra=(("Transfer-Encoding","chunked"),)))
            fails(fake(ctype="text/plain"))
            fails(fake(extra=(("X-Huge","x"*17000),)))
            fails(fake(insert,data=json.dumps({**good,"fields":{"value":{"integerValue":"99"}}}).encode(),write=True))
            before=len(fixture.requests)
            fails(fake(status=302,extra=(("Location",f"http://127.0.0.1:{fixture.server_port}/redirected"),)))
            check(len(fixture.requests)==before+1 and not any("/redirected" in x[1] for x in fixture.requests))
            start=time.monotonic();fails(fake(stall=4));check(time.monotonic()-start<4)
        finally:fixture.shutdown();thread.join(5)
print(f"Firestore emulator: {checks} actual native REST, typed JSON, CAS update/delete, grant, emulator rules, strict JSON, proxy/redirect, cap/deadline and distribution checks passed; native application {size} bytes.")
