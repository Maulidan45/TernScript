#!/usr/bin/env python3
"""Live bounded parallel transport, serial SQLite/Text callbacks, exact cap."""
import concurrent.futures as cf
import http.client, json, os, pathlib, secrets, socket, ssl, subprocess, tempfile, threading, time
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
checks=0
def check(ok, detail=None):
    global checks
    assert ok,detail
    checks+=1
def port():
    with socket.socket() as s:
        s.bind(("127.0.0.1",0))
        return s.getsockname()[1]
def request(p, ctx=None, token=None, path="/health", body=None):
    conn=(http.client.HTTPSConnection("localhost",p,context=ctx,timeout=12) if ctx else http.client.HTTPConnection("127.0.0.1",p,timeout=12))
    headers={}
    if token is not None:headers["Authorization"]="Bearer "+token
    if body is not None:headers["Content-Type"]="application/json"
    try:
        conn.request("GET" if body is None else "POST",path,body=body,headers=headers)
        r=conn.getresponse()
        return r.status,r.read()
    finally:conn.close()
def finish(proc, n):
    proc.wait(timeout=8)
    proc.log_reader.join(timeout=3)
    check(not proc.log_reader.is_alive())
    out=proc.stdout.read()
    err="".join(proc.log_lines)
    check(proc.returncode==0 and out=="0\n",(out,err))
    logs=[json.loads(x) for x in err.splitlines() if x.startswith("{")]
    check(len(logs)==n and sorted(x["sequence"] for x in logs)==list(range(1,n+1)),logs)
    return logs
def launch(exe,env):
    proc=subprocess.Popen([exe],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
    assert "listening" in proc.stderr.readline()
    proc.log_lines=[]
    proc.log_reader=threading.Thread(target=lambda: proc.log_lines.extend(proc.stderr),daemon=True)
    proc.log_reader.start()
    return proc
base={k:v for k,v in os.environ.items() if not k.startswith("TERN_") or k == "TERN_HTTP_WAKE_POLL"}
with tempfile.TemporaryDirectory() as tmp:
    root=pathlib.Path(tmp);f=root/"main.tern";exe=root/"server";p=port()
    f.write_text(f'use std.http\nfn f(id:Int)->Int=id\nprint(http.serve_routes({p},2,"GET","/metric",f))')
    (root/"ternscript.toml").write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{p}"]\n')
    subprocess.run([CLI,"build",f,"-o",exe],check=True)
    env={**base,"TERN_ALLOW_LISTEN":f"127.0.0.1:{p}","TERN_HTTP_ACCESS_LOG":"1"}
    for invalid in ["","0","9","01","-1","+2"," 2","2 ","２","999999999999999999999"]:
        r=subprocess.run([exe],env={**env,"TERN_HTTP_WORKERS":invalid},capture_output=True,text=True,timeout=3)
        check(r.returncode==0 and r.stdout=="64\n" and "listening" not in r.stderr and "invalid HTTP worker" in r.stderr)
    # Legacy default serial and opt-in workers; same compiled program.
    timings={}
    for workers in [None,"1","2","8"]:
        e=env.copy()
        if workers:e["TERN_HTTP_WORKERS"]=workers
        proc=launch(exe,e)
        try:
            with socket.create_connection(("127.0.0.1",p),timeout=5) as slow:
                slow.sendall(b"GET /health HTTP/1.1\r\n");time.sleep(.12)
                tick=time.monotonic()
                check(request(p,path="/metric/42")== (200,b"42"))
                elapsed=time.monotonic()-tick;timings[workers or "default"]=elapsed
                check(elapsed>2 if workers in (None,"1") else elapsed<1.5,(workers,elapsed))
                check(slow.recv(4096).startswith(b"HTTP/1.1 408"))
            logs=finish(proc,2)
            check(sorted(x["status"] for x in logs)==[200,408])
        finally:
            if proc.poll() is None:proc.kill();proc.wait()
    # Worker option cannot bypass the existing bind grant.
    r=subprocess.run([exe],env={**base,"TERN_HTTP_WORKERS":"8"},capture_output=True,text=True,timeout=3)
    check(r.stdout=="77\n" and "listening" not in r.stderr)
    # Both slots occupied: a third client's request stays in the OS backlog
    # until one slot finishes. The listener drains exactly three accepts.
    f.write_text(f'use std.http\nfn f(id:Int)->Int=id\nprint(http.serve_routes({p},3,"GET","/metric",f))')
    subprocess.run([CLI,"build",f,"-o",exe],check=True)
    proc=launch(exe,{**env,"TERN_HTTP_WORKERS":"2"})
    try:
        with socket.create_connection(("127.0.0.1",p),timeout=5) as a, socket.create_connection(("127.0.0.1",p),timeout=5) as b:
            a.sendall(b"GET /health HTTP/1.1\r\n")
            b.sendall(b"GET /health HTTP/1.1\r\n")
            time.sleep(.15);tick=time.monotonic()
            check(request(p,path="/metric/7")== (200,b"7"))
            check(2<time.monotonic()-tick<4.9)
            check(a.recv(4096).startswith(b"HTTP/1.1 408"))
            check(b.recv(4096).startswith(b"HTTP/1.1 408"))
        logs=finish(proc,3)
        check(sorted(x["status"] for x in logs)==[200,408,408])
    finally:
        if proc.poll() is None:proc.kill();proc.wait()
    # Exact cap can be smaller than the slot count. Exercise wake/drain
    # paths for all parallel worker values, including uneven batches.
    for workers in range(2,9):
        for limit in [1,workers+3]:
            f.write_text(f'use std.http\nfn f(id:Int)->Int=id\nprint(http.serve_routes({p},{limit},"GET","/metric",f))')
            subprocess.run([CLI,"build",f,"-o",exe],check=True)
            proc=launch(exe,{**env,"TERN_HTTP_WORKERS":str(workers)})
            try:
                # First request after an idle interval, subsequent ones
                # delivered in bursts that sometimes exhaust worker slots.
                time.sleep(.025)
                check(request(p,path="/metric/0")== (200,b"0"))
                with cf.ThreadPoolExecutor(max_workers=workers+1) as pool:
                    for i,(status,body) in enumerate(pool.map(lambda i: request(p,path=f"/metric/{i}"),range(1,limit)),1):
                        check(status==200 and body==str(i).encode(),(workers,limit,i))
                logs=finish(proc,limit)
                check(all(x["status"]==200 for x in logs))
                # No listener at exact cap, so nothing else can be accepted.
                with socket.socket() as probe:
                    probe.settimeout(.5)
                    check(probe.connect_ex(("127.0.0.1",p))!=0)
            finally:
                if proc.poll() is None:proc.kill();proc.wait()
    # TLS handshake and authenticated POSTs are concurrently transported, but all
    # app state and cleanup stays on the original thread.
    private=root/"private";private.mkdir(mode=0o700)
    store=root/"store";store.mkdir(mode=0o700)
    cert=private/"cert.pem";key=private/"key.pem"
    subprocess.run(["openssl","req","-x509","-newkey","ec","-pkeyopt","ec_paramgen_curve:prime256v1","-nodes","-days","1","-subj","/CN=localhost","-addext","subjectAltName=DNS:localhost,IP:127.0.0.1","-keyout",key,"-out",cert],check=True,capture_output=True)
    cert.chmod(0o600);key.chmod(0o600)
    token=secrets.token_hex(32);tokenfile=private/"token";tokenfile.write_text(token+"\n");tokenfile.chmod(0o600)
    p=port();count=48;maxconn=1+1+count+2+1+count
    f.write_text((ROOT/"examples/https_notes/main.tern").read_text().replace("8101",str(p)).replace(",100,",f",{maxconn},"))
    (root/"ternscript.toml").write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{p}"]\nnetwork_tls=true\nnetwork_bearer=true\ndatabase_store="notes"\n')
    subprocess.run([CLI,"build",f,"-o",exe],check=True)
    env={**base,"TERN_HTTP_WORKERS":"4","TERN_ALLOW_LISTEN":f"127.0.0.1:{p}","TERN_HTTP_ACCESS_LOG":"1","TERN_ALLOW_DB_STORE":"notes","TERN_DB_STORE_DIR":str(store),"TERN_HTTP_TLS_CERT_FILE":str(cert),"TERN_HTTP_TLS_KEY_FILE":str(key),"TERN_HTTP_BEARER_FILE":str(tokenfile)}
    ctx=ssl.create_default_context(cafile=str(cert))
    proc=launch(exe,env)
    try:
        with socket.create_connection(("127.0.0.1",p),timeout=5) as slow:
            time.sleep(.12)
            tick=time.monotonic()
            check(request(p,ctx,token)==(200,b"OK"))
            tls_fast=time.monotonic()-tick
            check(tls_fast<1.5,tls_fast)
            check(slow.recv(32)==b"")
        tick=time.monotonic()
        def post(i):
            val=f"note {i} 🌊"
            return i,val,request(p,ctx,token,f"/notes/{i}",json.dumps({"text":val}).encode())
        with cf.ThreadPoolExecutor(max_workers=8) as pool:
            for i,val,(status,data) in pool.map(post,range(count)):
                check(status==200 and json.loads(data)==val,i)
        elapsed=time.monotonic()-tick
        check(request(p,ctx,"0"*64,"/notes/999",b'{"text":"unauthorized"}')==(401,b""))
        with socket.create_connection(("127.0.0.1",p),timeout=5) as raw:
            with ctx.wrap_socket(raw,server_hostname="localhost") as secure:
                secure.sendall(b"POST /notes/999 HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: 999999\r\n\r\n")
                check(secure.recv(8192).startswith(b"HTTP/1.1 401"))
        check(request(p,ctx,token,"/count/0")== (200,str(count).encode()))
        def get(i):return i,request(p,ctx,token,f"/notes/{i}")
        with cf.ThreadPoolExecutor(max_workers=8) as pool:
            for i,(status,data) in pool.map(get,range(count)):
                check(status==200 and json.loads(data)==f"note {i} 🌊",i)
        logs=finish(proc,maxconn)
        check(sum(x["status"]==200 for x in logs)==maxconn-3)
        check(sum(x["status"]==0 for x in logs)==1 and sum(x["status"]==401 for x in logs)==2)
        check(token not in json.dumps(logs) and "note " not in json.dumps(logs))
    finally:
        if proc.poll() is None:proc.kill();proc.wait()
    # Reopen durable DB independently after workers drained.
    f.write_text('use std.db\nassert(db.open_store("notes")==0)\nprint(db.query("SELECT count(*) FROM notes"))')
    r=subprocess.run([CLI,"run",f],env=env,capture_output=True,text=True,timeout=15)
    check(r.returncode==0 and r.stdout==f"{count}\n")
print(f"{checks} parallel transport, bounds, authenticated TLS, serial DB/Text and lifecycle checks passed")
print(json.dumps({"slow_plain_fast_request_seconds":timings,"slow_tls_fast_request_seconds":tls_fast,"concurrent_tls_durable_posts":count,"post_seconds":elapsed},sort_keys=True))
