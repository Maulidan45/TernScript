#!/usr/bin/env python3
"""Real serial/parallel native HTTP admission and generated work-budget checks."""
import concurrent.futures as cf
import http.client
import json
import os
import pathlib
import secrets
import socket
import ssl
import subprocess
import tempfile
import time
from contextlib import contextmanager

ROOT = pathlib.Path(__file__).resolve().parents[1]
CLI = pathlib.Path(os.environ.get("TERN_TEST_CLI", ROOT / "target/release/ternscript")).resolve()
checks = 0
def check(ok, detail=None):
    global checks
    assert ok, detail
    checks += 1

def port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]

def request(p, path, token=None, body=None, ctx=None):
    conn = (http.client.HTTPSConnection("localhost", p, context=ctx, timeout=5)
            if ctx else http.client.HTTPConnection("127.0.0.1", p, timeout=5))
    headers = {}
    if token is not None:
        headers["Authorization"] = "Bearer " + token
    if body is not None:
        headers["Content-Type"] = "application/json"
    try:
        conn.request("GET" if body is None else "POST", path, body=body, headers=headers)
        r = conn.getresponse()
        return r.status, r.read(), r.getheader("Retry-After")
    finally:
        conn.close()

@contextmanager
def launch(exe, env):
    proc = subprocess.Popen([exe], env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    try:
        check("listening" in proc.stderr.readline())
        yield proc
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()

def finish(proc, statuses, expected="0\n"):
    out, err = proc.communicate(timeout=5)
    check(proc.returncode == 0 and out == expected, (out, err))
    logs = [json.loads(x) for x in err.splitlines() if x.startswith("{")]
    check(sorted(x["status"] for x in logs) == sorted(statuses), logs)
    check(sorted(x["sequence"] for x in logs) == list(range(1, len(statuses)+1)), logs)

base = {k:v for k,v in os.environ.items() if not k.startswith("TERN_") or k == "TERN_HTTP_WAKE_POLL"}
with tempfile.TemporaryDirectory() as tmp:
    root = pathlib.Path(tmp)
    src = root / "main.tern"
    exe = root / "app"
    token = secrets.token_hex(32)
    private = root / "private"
    private.mkdir(mode=0o700)
    tokenfile = private / "token"
    tokenfile.write_text(token+"\n"); tokenfile.chmod(0o600)
    cert = private / "cert.pem"; key = private / "key.pem"
    subprocess.run(["openssl","req","-x509","-newkey","ec","-pkeyopt","ec_paramgen_curve:prime256v1","-nodes","-days","1","-subj","/CN=localhost","-addext","subjectAltName=DNS:localhost,IP:127.0.0.1","-keyout",key,"-out",cert],check=True,capture_output=True)
    cert.chmod(0o600); key.chmod(0o600)
    ctx = ssl.create_default_context(cafile=str(cert))
    def build(text, p, extra=""):
        src.write_text(text)
        (root/"ternscript.toml").write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{p}"]\n'+extra)
        subprocess.run([CLI,"build",src,"-o",exe],check=True)
        return {**base,"TERN_ALLOW_LISTEN":f"127.0.0.1:{p}","TERN_HTTP_ACCESS_LOG":"1"}
    p=port()
    env=build(f'use std.http\nfn f(id:Int)->Int=id\nprint(http.serve_routes({p},1,"GET","/metric",f))',p)
    for k,max_value in [("TERN_HTTP_RATE_PER_SEC",10000),("TERN_HTTP_RATE_BURST",10000),("TERN_HTTP_HANDLER_FUEL",10000000)]:
        for value in ["","0","01","-1","+1"," 1","1 ","１",str(max_value+1),"999999999999999999999"]:
            r=subprocess.run([exe],env={**env,"TERN_HTTP_RATE_PER_SEC":"1",k:value},capture_output=True,text=True,timeout=3)
            check(r.returncode==0 and r.stdout=="64\n" and "listening" not in r.stderr and "TERN-R0106" in r.stderr,(k,value,r.stdout,r.stderr))
    r=subprocess.run([exe],env={**env,"TERN_HTTP_RATE_BURST":"1"},capture_output=True,text=True,timeout=3)
    check(r.stdout=="64\n" and "requires TERN_HTTP_RATE_PER_SEC" in r.stderr)
    for workers, tls in [("1",False),("4",False),("4",True)]:
        p=port()
        source=(ROOT/"examples/authenticated_notes/main.tern").read_text().replace("8100",str(p)).replace(",100,",",8,")
        if tls:source=source.replace("serve_routes_auth","serve_routes_tls_auth")
        store=root/("store"+workers+str(tls));store.mkdir(mode=0o700)
        env=build(source,p,'network_bearer=true\n'+('network_tls=true\n' if tls else '')+'database_store="notes"\n')
        env.update(TERN_HTTP_WORKERS=workers,TERN_HTTP_RATE_PER_SEC="1",TERN_HTTP_RATE_BURST="2",TERN_HTTP_HANDLER_FUEL="1000",TERN_ALLOW_DB_STORE="notes",TERN_DB_STORE_DIR=str(store),TERN_HTTP_BEARER_FILE=str(tokenfile),TERN_HTTP_TLS_CERT_FILE=str(cert),TERN_HTTP_TLS_KEY_FILE=str(key))
        with launch(exe,env) as proc:
            def req(path, body=None, auth=token):
                return request(p,path,auth,body,ctx if tls else None)
            check(req("/notes/100",'{"text":"unauthorized"}',None)[0]==401)
            # Duplicate header is invalid framing before shared admission.
            with socket.create_connection(("127.0.0.1",p),timeout=5) as raw:
                sock=ctx.wrap_socket(raw,server_hostname="localhost") if tls else raw
                try:
                    sock.sendall(f"GET /count/0 HTTP/1.1\r\nHost: localhost\r\nHost: duplicate\r\nAuthorization: Bearer {token}\r\n\r\n".encode())
                    check(sock.recv(4096).startswith(b"HTTP/1.1 400"))
                finally:
                    if tls:sock.close()
            check(req("/notes/1",'{"text":"one"}')[:2]==(200,b'"one"'))
            check(req("/notes/2",'{"text":"two"}')[:2]==(200,b'"two"'))
            check(req("/notes/3",'{"text":"must not write"}')==(429,b"","1"))
            time.sleep(1.1)
            check(req("/count/0")[:2]==(200,b"2"))
            check(req("/count/0")==(429,b"","1"))
            time.sleep(1.1)
            check(req("/notes/3")[:2]==(200,b'""'))
            finish(proc,[401,400,200,200,429,200,429,200])
    # Eight simultaneous authenticated/framed requests share one bucket.
    p=port();env=build(f'use std.http\nfn f(id:Int)->Int=id\nprint(http.serve_routes({p},8,"GET","/metric",f))',p)
    with launch(exe,{**env,"TERN_HTTP_WORKERS":"4","TERN_HTTP_RATE_PER_SEC":"1","TERN_HTTP_RATE_BURST":"3"}) as proc:
        with cf.ThreadPoolExecutor(max_workers=8) as pool:
            results=list(pool.map(lambda n:request(p,f"/metric/{n}"),range(8)))
        check(sorted(r[0] for r in results)==[200]*3+[429]*5,results)
        check(all(r[1]==b"" and r[2]=="1" for r in results if r[0]==429))
        finish(proc,[200]*3+[429]*5)
    # Default burst equals rate, disabled fuel leaves standalone work unchanged.
    p=port();env=build(f'use std.http\nfn f(id:Int)->Int=id\nprint(http.serve_routes({p},3,"GET","/metric",f))',p)
    with launch(exe,{**env,"TERN_HTTP_RATE_PER_SEC":"2"}) as proc:
        check(request(p,"/metric/1")[0]==200)
        check(request(p,"/metric/2")[0]==200)
        check(request(p,"/metric/3")==(429,b"","1"))
        finish(proc,[200,200,429])
    # Work charges reset per request; main entry work outside dispatch is not charged.
    p=port();env=build(f"""use std.http
for j in 0..100 {{}}
fn f(id:Int)->Int {{
    var n=0
    for i in 0..3 {{ n+=1 }}
    return n+id
}}
print(http.serve_routes({p},3,"GET","/metric",f))
""",p)
    with launch(exe,{**env,"TERN_HTTP_WORKERS":"4","TERN_HTTP_HANDLER_FUEL":"10"}) as proc:
        for i in range(3):
            check(request(p,f"/metric/{i}")[:2]==(200,str(i+3).encode()))
        finish(proc,[200,200,200])
    # Empty loops and recursion all consume units, not only nonempty statements.
    for name, function in [
        ("while", "fn f(id:Int)->Int { while id>=0 {}\n return 0 }"),
        ("range", "fn f(id:Int)->Int { for i in 0..id {}\n return 0 }"),
        ("foreach", "fn f(id:Int)->Int { let a=[1,2,3,4,5,6,7,8,9,10]\n for i in a {}\n return 0 }"),
        ("recursive", "fn f(id:Int)->Int { if id==0 { return 0 }\n return f(id-1) }"),
    ]:
        p=port();env=build(f'use std.http\n{function}\nprint(http.serve_routes({p},1,"GET","/metric",f))',p)
        for workers in ["1","4"]:
            with launch(exe,{**env,"TERN_HTTP_WORKERS":workers,"TERN_HTTP_HANDLER_FUEL":"5"}) as proc:
                try:
                    response=request(p,"/metric/1000000")
                    check(False,(name,response))
                except (http.client.RemoteDisconnected,ConnectionResetError):
                    check(True)
                out,err=proc.communicate(timeout=3)
                check(proc.returncode==76 and out=="" and "TERN-R0105: HTTP handler work budget exhausted" in err,(name,out,err))
print(f"PASS {checks} admission/work-budget checks (serial, parallel, TLS, bearer, DB mutation denial, reset, empty loops, recursion)")
