#!/usr/bin/env python3
"""Real Firestore emulator, isolated loopback project and generated native executables."""
import hashlib
import json
import os
import pathlib
import socket
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[1]
CLI = pathlib.Path(sys.argv[1]).resolve()
JAR = pathlib.Path(sys.argv[2]).resolve()
assert JAR.stat().st_size == 63634791
with JAR.open("rb") as stream:
    assert hashlib.file_digest(stream, "sha256").hexdigest() == "9d43599ed6151199e8d604dc87fac51218e49e5f3a48519b1ae560bbe5e3382d"
PROJECT = "demo-ternscript"
base = {k: v for k, v in os.environ.items() if not k.upper().startswith(
    ("TERN_FIRESTORE_", "TERN_ALLOW_FIRESTORE", "GOOGLE_", "FIREBASE_", "GCLOUD_", "FIRESTORE_"))
    and k.lower() not in ("http_proxy", "https_proxy", "all_proxy", "no_proxy")}
# Only the explicitly selected, private native Windows library is retained.
if os.name == "nt":
    from private_windows_fixture import private_acl
    dll = pathlib.Path(os.environ["TERN_FIRESTORE_CURL_DLL"])
    private_acl(dll)
    base["TERN_FIRESTORE_CURL_DLL"] = str(dll)
elif "TERN_FIRESTORE_LIB" in os.environ:
    base["TERN_FIRESTORE_LIB"] = os.environ["TERN_FIRESTORE_LIB"]
checks = 0

def check(ok, detail=None):
    global checks
    assert ok, detail
    checks += 1

def run(args, env=base):
    return subprocess.run(list(map(str, args)), env=env, text=True, capture_output=True, timeout=90,
                          encoding="utf-8", errors="replace")

def build(source, output):
    r = run([CLI, "build", source, "-o", output])
    check(r.returncode == 0, (r.stdout, r.stderr))
    return output

def record(v):
    return {"fields": {"value": {"integerValue": str(v)}}}

with tempfile.TemporaryDirectory(prefix="tern-real-firestore-") as raw:
    p = pathlib.Path(raw)
    rules = p / "firestore.rules"
    rules.write_text("rules_version = '2'; service cloud.firestore { match /databases/{database}/documents { match /{document=**} { allow read, write: if false; } } }\n", encoding="utf-8")
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    ext = ".exe" if os.name == "nt" else ""
    # Compile before reserving ports, minimizing the handoff window.
    read = build(ROOT / "examples/firestore/main.tern", p / ("read" + ext))
    mutate = build(ROOT / "examples/firestore_mutation/main.tern", p / ("mutate" + ext))

    def stop(proc):
        if proc.poll() is None:
            proc.terminate()
            try:
                proc.wait(10)
            except subprocess.TimeoutExpired:
                proc.kill();proc.wait(10)

    def launch():
        # Hold both distinct loopback ports until just before spawning. Retry
        # only an explicitly reported bind conflict before any test request.
        for attempt in range(3):
            with socket.socket() as api, socket.socket() as websocket:
                api.bind(("127.0.0.1",0));websocket.bind(("127.0.0.1",0))
                port=api.getsockname()[1];ws=websocket.getsockname()[1]
                assert port!=ws
            log_path=p/f"startup-{attempt}.log"
            with log_path.open("w",encoding="utf-8") as log:
                proc=subprocess.Popen(["java","-Xmx512m","-XX:ActiveProcessorCount=2",
                    "-Dio.netty.eventLoopThreads=2","-jar",str(JAR),"--host","127.0.0.1",
                    "--port",str(port),"--websocket_port",str(ws),"--project_id",PROJECT,
                    "--single_project_mode","true","--single_project_mode_error","true","--rules",str(rules)],
                    env=base,stdout=log,stderr=subprocess.STDOUT)
            ready=False
            try:
                end=time.monotonic()+75
                while time.monotonic()<end:
                    out=log_path.read_text(encoding="utf-8",errors="replace")
                    if proc.poll() is not None:break
                    if f"API endpoint: http://127.0.0.1:{port}" in out and "Dev App Server is now running." in out:
                        ready=True;return proc,port,log_path
                    time.sleep(.25)
                if proc.poll() is not None and "java.net.BindException: Address already in use" in out and attempt<2:
                    print(f"Firestore isolated startup bind collision (attempt {attempt+1}); selecting fresh ports before testing",flush=True)
                    continue
                raise RuntimeError(out[-4000:])
            finally:
                if not ready:stop(proc)
        raise RuntimeError("Firestore startup retry bound exceeded")

    proc,port,log_path=launch()
    url=f"http://127.0.0.1:{port}/v1/projects/{PROJECT}/databases/(default)/documents"
    env=base|{"TERN_FIRESTORE_EMULATOR":"1","TERN_FIRESTORE_PORT":str(port),"TERN_ALLOW_FIRESTORE_EMULATOR":PROJECT}
    writer=env|{"TERN_ALLOW_FIRESTORE_WRITE":PROJECT,"TERN_ALLOW_FIRESTORE_DELETE":PROJECT}
    def request(method,path,payload=None,admin=True):
        headers={"Content-Type":"application/json"}
        if admin:headers["Authorization"]="Bearer owner"
        req=urllib.request.Request(url+path,None if payload is None else json.dumps(payload).encode(),headers=headers,method=method)
        try:
            with opener.open(req,timeout=3) as response:return response.status,json.load(response)
        except urllib.error.HTTPError as e:return e.code,json.load(e)
    try:
        end=time.monotonic()+15
        while True:
            if proc.poll() is not None or time.monotonic()>end:raise RuntimeError(log_path.read_text(encoding="utf-8",errors="replace")[-4000:])
            try:
                if request("GET","/scores/probe")[0]==404:break
            except (urllib.error.URLError,TimeoutError,ConnectionError):pass
            time.sleep(.25)
        check(request("GET", "/scores/probe", admin=False)[0] == 403)
        check(request("POST", "/scores?documentId=denied", record(1), admin=False)[0] == 403)
        check(request("POST", "/scores?documentId=probe", record(-(2**63)))[0] == 200)
        r = run([read], env)
        check(r.returncode == 0 and r.stdout.splitlines() == ["-9223372036854775808", "0"], r)
        check(run([read], env | {"TERN_ALLOW_FIRESTORE_EMULATOR": "wrong"}).returncode == 72)
        check(run([mutate], env).returncode == 72)
        check(request("GET", "/scores/casdemo")[0] == 404)
        r = run([mutate], writer)
        check(r.returncode == 0 and r.stdout.splitlines() == ["1", "1", "20", "1", "1", "true", "1", "1"], r)
        check(request("GET", "/scores/casdemo")[0] == 404)
        check(request("GET", "/scores/flagdemo")[0] == 404)
        check(request("GET", "/scores/probe")[1]["fields"] == record(-(2**63))["fields"])
        check(request("GET", "/scores/denied")[0] == 404)
        print(f"PASS {checks} real Firestore emulator 1.19.8 native {sys.platform} checks; local synthetic project only")
    finally:
        stop(proc)
