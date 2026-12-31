#!/usr/bin/env python3
"""Run actual native Rust curl transport against test-only local TLS mapping.
No request to the internet, no real Google credentials or project.
"""
import contextlib,http.server,json,os,pathlib,re,socket,ssl,subprocess,tempfile,threading,time,urllib.parse
ROOT=pathlib.Path(__file__).resolve().parents[1]
CARGO=os.environ.get("TERN_CARGO","cargo")
OPENSSL=os.environ.get("TERN_OPENSSL","openssl")
if os.name=="nt":from private_windows_fixture import private_acl,private_dir_acl
env0={k:v for k,v in os.environ.items() if not k.startswith(("OPENSSL_","SSL_","TERN_FIRESTORE_","TERN_ALLOW_FIRESTORE","GOOGLE_","FIRESTORE_","FIREBASE_","GCLOUD_")) and k not in ("SSLKEYLOGFILE","CURL_CA_BUNDLE","CURL_SSL_BACKEND")}
if os.name=="nt":env0["TERN_FIRESTORE_CURL_DLL"]=os.environ["TERN_FIRESTORE_CURL_DLL"]
def must(args):
    r=subprocess.run([str(a) for a in args],env=env0,text=True,capture_output=True,timeout=30);assert r.returncode==0,(r.stdout,r.stderr);return r.stdout
with tempfile.TemporaryDirectory(prefix="tern-cloud-tls.",dir=ROOT.parent) as d:
    p=pathlib.Path(d)
    if os.name=="nt":private_dir_acl(p)
    else:p.chmod(0o700)
    def ca(n):
        cert=p/(n+".pem");key=p/(n+".key")
        must([OPENSSL,"req","-x509","-newkey","ec","-pkeyopt","ec_paramgen_curve:prime256v1","-nodes","-days","1","-subj","/CN="+n,"-addext","basicConstraints=critical,CA:TRUE","-keyout",key,"-out",cert])
        return cert,key
    trust,trustkey=ca("TernTestCA");wrongca,_=ca("TernUntrustedCA")
    def leaf(host):
        k=p/(host+".key");csr=p/(host+".csr");cert=p/(host+".pem")
        ext=p/(host+".ext");ext.write_text("basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature\nextendedKeyUsage=serverAuth\nsubjectAltName=DNS:"+host+"\n")
        must([OPENSSL,"req","-new","-newkey","ec","-pkeyopt","ec_paramgen_curve:prime256v1","-nodes","-subj","/CN="+host,"-keyout",k,"-out",csr])
        must([OPENSSL,"x509","-req","-in",csr,"-CA",trust,"-CAkey",trustkey,"-CAcreateserial","-days","1","-extfile",ext,"-out",cert])
        return cert,k
    good=leaf("firestore.googleapis.com");bad=leaf("wrong.invalid")
    rootpath="/v1/projects/tern-local-test/databases/(default)/documents/scores"
    expected={"Bearer eyJhbGciOiJSUzI1NiIsImtpZCI6InN5bnRoZXRpYy1maXh0dXJlLWtleSIsInR5cCI6IkpXVCJ9.eyJpc3MiOiJodHRwczovL3NlY3VyZXRva2VuLmdvb2dsZS5jb20vdGVybi1sb2NhbC10ZXN0IiwiYXVkIjoidGVybi1sb2NhbC10ZXN0Iiwic3ViIjoic3ludGhldGljLXVzZXIiLCJpYXQiOjE3MDAwMDAwMDAsImF1dGhfdGltZSI6MTcwMDAwMDAwMCwiZXhwIjoyMjAwMDAwMDAwfQ.c2lnbmF0dXJl","Bearer ya29.synthetic-cloud-token_1","Bearer ya29.synthetic-cloud-token_2"}
    class Handler(http.server.BaseHTTPRequestHandler):
        def log_message(self,*a):pass
        def do_GET(self):self.reply()
        def do_POST(self):
            self.reply(json.loads(self.rfile.read(int(self.headers.get("Content-Length","0")))))
        def do_PATCH(self):
            self.reply(json.loads(self.rfile.read(int(self.headers.get("Content-Length","0")))))
        def do_DELETE(self):self.reply()
        def reply(self,payload=None):
            self.server.requests.append((self.command,self.path,self.headers.get("Authorization"),self.connection.version(),payload))
            url=urllib.parse.urlsplit(self.path);q=urllib.parse.parse_qs(url.query)
            commit=url.path.endswith("/documents:commit")
            if commit:
                assert self.command=="POST" and len(payload["writes"])==1
                write=payload["writes"][0]
                nm=write["update"]["name"] if "update" in write else write["delete"]
                assert nm.startswith("projects/tern-local-test/databases/(default)/documents/scores/")
                key=nm.rsplit("/",1)[-1]
            else:key=q.get("documentId",[""])[0] if self.command=="POST" else url.path.rsplit("/",1)[-1]
            base_time="2026-01-01T00:00:00.123456Z"
            def record():
                value,stamp=self.server.records.get(key,({"integerValue":"31"},base_time))
                return {"name":"projects/tern-local-test/databases/(default)/documents/scores/"+key,
                      "fields":{"value":value},"createTime":"2026-01-01T00:00:00Z","updateTime":stamp}
            def error(code,st):return code,{"error":{"code":code,"message":"synthetic error","status":st}}
            if self.headers.get("Authorization") not in expected:
                status,data=error(401,"UNAUTHENTICATED")
            else:
                status=200
                data=record()
                mapping={"missing":(404,"NOT_FOUND"),"unauth":(401,"UNAUTHENTICATED"),"denied":(403,"PERMISSION_DENIED"),"duplicate":(409,"ALREADY_EXISTS"),"rate":(429,"RESOURCE_EXHAUSTED"),"servererror":(500,"INTERNAL")}
                if key in mapping:status,data=error(*mapping[key])
                elif key in self.server.records and self.server.records[key][0] is None:status,data=error(404,"NOT_FOUND")
                elif self.command=="POST" and not commit and key=="boolflag":
                    assert payload=={"fields":{"value":{"booleanValue":True}}}
                    self.server.records[key]=(payload["fields"]["value"],base_time);data=record()
                elif commit:
                    assert write["currentDocument"]=={"updateTime":data["updateTime"]},(write,data)
                    if "update" in write:assert write["updateMask"]=={"fieldPaths":["value"]},write
                    if key in ("stale","staledelete"):status,data=error(400,"FAILED_PRECONDITION")
                    elif "update" in write:
                        stamp="2026-01-01T00:00:01.123456Z"
                        self.server.records[key]=(write["update"]["fields"]["value"],stamp)
                        data={"writeResults":[{"updateTime":stamp}],"commitTime":stamp}
                    else:
                        self.server.records[key]=(None,base_time)
                        data={"writeResults":[{}],"commitTime":"2026-01-01T00:00:02.123456Z"}
                if key=="badmissing":status,data=error(404,"PERMISSION_DENIED")
                if key=="wrongname":data["name"]="projects/incorrect/databases/(default)/documents/scores/probe"
                if key=="badint":data["fields"]["value"]["integerValue"]=31
                if key=="noncanonical":data["fields"]["value"]["integerValue"]="031"
                if key=="wrongvalue":data["fields"]["value"]["integerValue"]="99"
                if key=="huge":data["fields"]["extra"]={"stringValue":"x"*9000}
                if key=="redirect":status=302
                if key=="badack" and commit:data={"writeResults":[{},{}],"commitTime":base_time}
                if key=="budget":time.sleep(1.7)
                if key=="stall":time.sleep(4)
            raw=json.dumps(data).encode()
            if key=="duplicatefield":raw=raw.replace(b'"integerValue": "31"',b'"integerValue": "31", "integerValue": "32"')
            try:
                self.send_response(status)
                self.send_header("Content-Type","text/plain" if key=="wrongctype" else "application/json")
                if status==302:self.send_header("Location",f"https://firestore.googleapis.com:{self.server.server_port}/redirected")
                self.send_header("Content-Length",str(len(raw)));self.end_headers();self.wfile.write(raw)
            except (BrokenPipeError,ConnectionResetError,ssl.SSLError):pass
    @contextlib.contextmanager
    def server(cert,version):
        s=http.server.ThreadingHTTPServer(("127.0.0.1",0),Handler);s.daemon_threads=True;s.requests=[];s.records={}
        ctx=ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER);ctx.minimum_version=version;ctx.maximum_version=version
        ctx.load_cert_chain(cert[0],cert[1]);s.socket=ctx.wrap_socket(s.socket,server_side=True)
        t=threading.Thread(target=s.serve_forever,daemon=True);t.start()
        try:yield s
        finally:s.shutdown();s.server_close();t.join(5)
    token=p/"token";token.write_text("synthetic")
    if os.name=="nt":private_acl(token)
    else:token.chmod(0o600)
    with server(good,ssl.TLSVersion.TLSv1_2) as v12, server(good,ssl.TLSVersion.TLSv1_3) as v13, server(bad,ssl.TLSVersion.TLSv1_2) as wrong:
        e=env0|{"TERN_CLOUD_TLS_TEST":"1","TERN_FIRESTORE_TOKEN_FILE":str(token),"TERN_FIRESTORE_CLOUD":"1",
          "TERN_ALLOW_FIRESTORE_CLOUD":"tern-local-test","TERN_FIRESTORE_CLOUD_AUTH":"firebase_id","TERN_TEST_CA":str(trust),
          "TERN_TEST_WRONG_CA":str(wrongca),"TERN_TEST_TLS12_PORT":str(v12.server_port),"TERN_TEST_TLS13_PORT":str(v13.server_port),
          "TERN_TEST_WRONGHOST_PORT":str(wrong.server_port)}
        # Cargo injects SSL_CERT_FILE/SSL_CERT_DIR when launching tests.
        # Build the test binary without credentials and then run that exact
        # binary with a clean environment, like the native CLI application.
        build=subprocess.run([CARGO,"test","-p","tern-firestore","--offline","--locked","--no-run","--message-format=json"],cwd=ROOT,env=env0,text=True,capture_output=True,timeout=180)
        assert build.returncode==0,build.stderr
        artifacts=[json.loads(line) for line in build.stdout.splitlines() if line.startswith("{")]
        binaries=[a["executable"] for a in artifacts if a.get("reason")=="compiler-artifact" and a.get("profile",{}).get("test") and a.get("target",{}).get("name")=="tern_firestore" and a.get("executable")]
        assert len(binaries)==1,binaries
        r=subprocess.run([binaries[0],"--ignored","--exact","cloud_tests::actual_cloud_https_fixture","--nocapture","--test-threads=1"],cwd=ROOT,env=e,text=True,capture_output=True,timeout=30)
        assert r.returncode==0,(r.stdout,r.stderr)
        print(r.stdout.strip())
        requests=v12.requests+v13.requests
        assert not wrong.requests
        assert {x[2] for x in requests}==expected
        assert all(x[1].startswith(rootpath) or x[1]=="/v1/projects/tern-local-test/databases/(default)/documents:commit" for x in requests)
        assert not any(x[1].endswith("/forbidden") or "documentId=forbidden" in x[1] or x[1].endswith("/redirected") for x in requests)
        for key in ("rate","redirect","duplicate","servererror"):
            assert sum(x[1].endswith("/"+key) or x[1].endswith("="+key) for x in requests)==1,key
        assert all(x[3]=="TLSv1.2" for x in v12.requests) and all(x[3]=="TLSv1.3" for x in v13.requests)
        assert sum(x[0]=="POST" and x[4]=={"fields":{"value":{"integerValue":"31"}}} for x in requests)==3
        commits=[x[4]["writes"][0] for x in requests if x[1].endswith("/documents:commit")]
        assert sum("update" in w and w["update"]["name"].endswith("/casrecord") and w["update"]["fields"]=={"value":{"integerValue":"41"}} for w in commits)==1
        assert sum(w.get("delete","").endswith("/casrecord") and w["currentDocument"]["updateTime"]=="2026-01-01T00:00:01.123456Z" for w in commits)==1
        assert not any("mismatch" in json.dumps(w) for w in commits)
        assert sum("update" in w and w["update"]["name"].endswith("/stale") for w in commits)==1
        assert sum(w.get("delete","").endswith("/staledelete") for w in commits)==1
        assert sum("update" in w and w["update"]["name"].endswith("/badack") for w in commits)==1
        assert sum("update" in w and w["update"]["name"].endswith("/budget") for w in commits)==1
        print(f"Fixture observed {len(requests)} authenticated HTTPS requests, both TLS versions and synthetic token modes, denied writes, no redirect/retry, wrong hostname no HTTP. No live Google service.")
