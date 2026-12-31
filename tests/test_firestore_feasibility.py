#!/usr/bin/env python3
import contextlib,json,os,pathlib,socket,subprocess,tempfile,time,urllib.request,urllib.error
BASE=pathlib.Path(os.environ.get("TERN_FIRESTORE_TEST_BASE",pathlib.Path(__file__).resolve().parents[2]/".tern-firestore")).resolve();jar=BASE/"cloud-firestore-emulator-v1.19.8.jar"
with tempfile.TemporaryDirectory(prefix="fixture.",dir=BASE) as d:
    p=pathlib.Path(d);rules=p/"firestore.rules"
    rules.write_text("rules_version = '2'; service cloud.firestore { match /databases/{database}/documents { match /{document=**} { allow read, write: if false; } } }\n")
    with socket.socket() as s:s.bind(("127.0.0.1",0));port=s.getsockname()[1]
    project="demo-ternscript"
    base=f"http://127.0.0.1:{port}/v1/projects/{project}/databases/(default)/documents"
    log=p/"server.log"
    def request(method,path,doc=None,admin=False):
        headers={"Content-Type":"application/json"}
        if admin:headers["Authorization"]="Bearer owner" # emulator-only admin bypass
        body=None if doc is None else json.dumps(doc).encode()
        req=urllib.request.Request(base+path,body,headers,method=method)
        try:
            with urllib.request.urlopen(req,timeout=4) as r:return r.status,json.load(r)
        except urllib.error.HTTPError as e:return e.code,json.load(e)
    with log.open("w") as out:
        proc=subprocess.Popen(["java","-Xmx512m","-XX:ActiveProcessorCount=2","-Dio.netty.eventLoopThreads=2","-jar",str(jar),"--host","127.0.0.1","--port",str(port),"--project_id",project,"--single_project_mode","true","--single_project_mode_error","true","--rules",str(rules)],env={k:v for k,v in os.environ.items() if not k.startswith(("GOOGLE_","FIREBASE_","GCLOUD_","FIRESTORE_"))},stdout=out,stderr=subprocess.STDOUT)
        try:
            end=time.monotonic()+25
            while True:
                if proc.poll() is not None or time.monotonic()>end:raise RuntimeError(log.read_text()[-3000:])
                try:
                    status,_=request("GET","/scores/probe",admin=True)
                    if status==404:break
                except (urllib.error.URLError,TimeoutError,ConnectionResetError):pass
                time.sleep(.2)
            doc={"fields":{"value":{"integerValue":str(-(2**63))}}}
            status,res=request("POST","/scores?documentId=probe",doc)
            assert status==403,(status,res)
            status,res=request("POST","/scores?documentId=probe",doc,admin=True)
            assert status==200 and res["fields"]==doc["fields"],(status,res)
            status,res=request("GET","/scores/probe",admin=True)
            assert status==200 and res["fields"]==doc["fields"],(status,res)
            status,res=request("GET","/scores/probe")
            assert status==403,(status,res)
            status,res=request("POST","/scores?documentId=probe",doc,admin=True)
            assert status==409,(status,res)
            status,res=request("GET","/scores/missing",admin=True)
            assert status==404,(status,res)
            doc={"fields":{"value":{"integerValue":str(2**63-1)}}}
            status,res=request("PATCH","/scores/probe",doc,admin=True)
            assert status==200 and res["fields"]==doc["fields"],(status,res)
            status,res=request("GET","/scores/probe",admin=True)
            assert status==200 and res["fields"]==doc["fields"],(status,res)
            print("Firestore emulator 1.19.8: 8 actual REST checks; Int64 min/max, duplicate/missing, no-auth denied, emulator-only admin writes/reads.")
        finally:
            proc.terminate()
            try:proc.wait(timeout=10)
            except subprocess.TimeoutExpired:proc.kill();proc.wait()
