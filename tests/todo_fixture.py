"""Shared synthetic fixture for Todo HTTP/native and real-browser tests."""
import contextlib
import http.client
import json
import os
import pathlib
import shutil
import socket
import subprocess
import time

ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
BASE={k:v for k,v in os.environ.items() if not k.startswith("TERN_") or k == "TERN_HTTP_WAKE_POLL"}

def port():
    with socket.socket() as s:
        s.bind(("127.0.0.1",0))
        return s.getsockname()[1]

def fixture(root):
    root.mkdir(mode=0o700,parents=True,exist_ok=True)
    project=root/"project"
    shutil.copytree(ROOT/"examples/todo",project)
    backend=port();dev=port()
    while dev==backend:dev=port()
    for name in ["server.tern","ternscript.toml"]:
        p=project/name;p.write_text(p.read_text().replace("8110",str(backend)))
    contract=subprocess.run([CLI,"contracts",project/"server.tern"],capture_output=True,check=True,timeout=15)
    (project/"ui/contracts.json").write_bytes(contract.stdout)
    store=root/"store";store.mkdir(mode=0o700)
    env={**BASE,"TERN_ALLOW_LISTEN":f"127.0.0.1:{backend}","TERN_ALLOW_DB_STORE":"todos","TERN_DB_STORE_DIR":str(store),"TERN_HTTP_HANDLER_FUEL":"20000","TERN_HTTP_WORKERS":"4"}
    return project,backend,dev,store,env

@contextlib.contextmanager
def running(args,env,log,ready):
    with log.open("w+") as out:
        proc=subprocess.Popen(args,env=env,stdin=subprocess.DEVNULL,stdout=out,stderr=out)
        try:
            deadline=time.monotonic()+15
            while time.monotonic()<deadline:
                if proc.poll() is not None:break
                if ready in log.read_text():break
                time.sleep(.03)
            assert proc.poll() is None and ready in log.read_text(),(args,log.read_text())
            yield proc
        finally:
            if proc.poll() is None:proc.terminate()
            try:proc.wait(timeout=8)
            except subprocess.TimeoutExpired:proc.kill();proc.wait()

def request(port,path,body=None,*,raw=None,method=None):
    conn=http.client.HTTPConnection("127.0.0.1",port,timeout=4)
    try:
        if raw is not None:
            payload=raw;headers={"Content-Type":"application/json"}
        elif body is not None:
            payload=json.dumps(body,ensure_ascii=False).encode();headers={"Content-Type":"application/json"}
        else:
            payload=None;headers={}
        conn.request(method or ("POST" if payload is not None else "GET"),path,body=payload,headers=headers)
        r=conn.getresponse()
        data=r.read()
        if r.status==200 and r.getheader("Content-Type","").startswith("application/json"):
            return r.status,json.loads(data)
        return r.status,data
    finally:conn.close()
