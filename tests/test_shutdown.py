#!/usr/bin/env python3
"""Real Linux process signals, stop-accepting and drain tests."""
import http.client
import json
import os
import pathlib
import signal
import socket
import ssl
import subprocess
import tempfile
import threading
import time

ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
base={k:v for k,v in os.environ.items() if not k.startswith("TERN_") or k == "TERN_HTTP_WAKE_POLL"}
checks=0
def check(ok, detail=None):
    global checks
    assert ok,detail
    checks+=1
def port():
    with socket.socket() as s:
        s.bind(("127.0.0.1",0));return s.getsockname()[1]
def wait_for(fn,seconds=5):
    deadline=time.monotonic()+seconds
    while time.monotonic()<deadline:
        if fn():return True
        time.sleep(.01)
    return False
def launch(exe,env):
    proc=subprocess.Popen([exe],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
    proc.lines=[]
    proc.reader=threading.Thread(target=lambda:proc.lines.extend(iter(proc.stderr.readline,"")),daemon=True)
    # append one line at a time; list.extend consumes the iterator incrementally
    proc.reader.start()
    check(wait_for(lambda:any("listening" in x for x in proc.lines) or proc.poll() is not None),proc.lines)
    check(proc.poll() is None and any("listening" in x for x in proc.lines),proc.lines)
    return proc
def socket_count(proc):
    try:
        n=0
        for f in pathlib.Path(f"/proc/{proc.pid}/fd").iterdir():
            try:n+=os.readlink(f).startswith("socket:[")
            except FileNotFoundError:pass
        return n
    except FileNotFoundError:return 0
def connect_accepted(proc,p):
    count=socket_count(proc)
    sock=socket.create_connection(("127.0.0.1",p),timeout=5)
    check(wait_for(lambda:socket_count(proc)>count),proc.lines)
    return sock
def read_all(sock):
    chunks=[]
    while True:
        data=sock.recv(4096)
        if not data:break
        chunks.append(data)
    return b"".join(chunks)
def logs(proc):
    return [json.loads(x) for x in proc.lines if x.startswith("{")]
def finish(proc, statuses, *, graceful=True, stdout="0\n"):
    proc.wait(timeout=10);proc.reader.join(timeout=3)
    check(not proc.reader.is_alive())
    output=proc.stdout.read()
    check(proc.returncode==0 and output==stdout,(proc.returncode,output,proc.lines))
    events=logs(proc)
    check(sorted(x["sequence"] for x in events)==list(range(1,len(statuses)+1)),events)
    check(sorted(x["status"] for x in events)==sorted(statuses),events)
    check(any("accepted connections drained; status 0" in x for x in proc.lines)==graceful,proc.lines)
def cleanup(proc):
    if proc.poll() is None:proc.kill();proc.wait()
    proc.reader.join(timeout=3)
    proc.stdout.close();proc.stderr.close()
def refuse(p):
    with socket.socket() as s:
        s.settimeout(.5)
        return s.connect_ex(("127.0.0.1",p))!=0

with tempfile.TemporaryDirectory() as tmp:
    root=pathlib.Path(tmp); source=root/"main.tern"; exe=root/"server"; p=port()
    source.write_text(f'use std.http\nfn metric(id:Int)->Int=id\nprint(http.serve_routes({p},100,"GET","/metric",metric))')
    (root/"ternscript.toml").write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{p}"]\n')
    subprocess.run([CLI,"build",source,"-o",exe],check=True)
    env={**base,"TERN_ALLOW_LISTEN":f"127.0.0.1:{p}","TERN_HTTP_ACCESS_LOG":"1"}
    for value in ["","0","true","01","1 "," 1","２","2","-1","+1"]:
        r=subprocess.run([exe],env={**env,"TERN_HTTP_GRACEFUL":value},capture_output=True,text=True,timeout=3)
        check(r.returncode==0 and r.stdout=="64\n" and "TERN-R0107" in r.stderr and "listening" not in r.stderr)
        check(refuse(p))
    # Explicit opt-in only. Default server retains original signal semantics.
    for sig in [signal.SIGTERM,signal.SIGINT]:
        proc=launch(exe,env)
        try:
            proc.send_signal(sig);proc.wait(timeout=4)
            check(proc.returncode==-sig,(sig,proc.returncode))
            check(refuse(p))
        finally:cleanup(proc)
    for workers in [1,2,8]:
        e={**env,"TERN_HTTP_GRACEFUL":"1","TERN_HTTP_WORKERS":str(workers)}
        for sig in [signal.SIGTERM,signal.SIGINT]:
            # Idle shutdown, no accepted requests.
            proc=launch(exe,e)
            try:
                proc.send_signal(sig)
                finish(proc,[])
                check(refuse(p))
            finally:cleanup(proc)
            # Send a deliberately incomplete header to an observed accepted fd.
            # Signal while the socket is blocked waiting for the rest of it.
            proc=launch(exe,e)
            queued=None
            try:
                with connect_accepted(proc,p) as sock:
                    sock.sendall(b"GET /metric/42 HTTP/1.1\r\n")
                    proc.send_signal(sig)
                    if workers>1:
                        check(wait_for(lambda:any("stopped accepting" in line for line in proc.lines)),proc.lines)
                        check(refuse(p))
                    else:
                        # Serial serving may leave backlog open until current
                        # accepted socket completes, but must not run queued work.
                        queued=socket.create_connection(("127.0.0.1",p),timeout=5)
                        queued.sendall(b"GET /metric/999 HTTP/1.1\r\nHost: localhost\r\n\r\n")
                    # A second stop request is idempotent while draining.
                    proc.send_signal(signal.SIGTERM if sig==signal.SIGINT else signal.SIGINT)
                    sock.sendall(b"Host: localhost\r\n\r\n")
                    response=read_all(sock)
                    check(response.startswith(b"HTTP/1.1 200") and response.endswith(b"\r\n42"),response)
                finish(proc,[200])
                check(refuse(p))
                if queued:
                    try:data=read_all(queued)
                    except ConnectionResetError:data=b""
                    check(not data.startswith(b"HTTP/1.1 200"),data)
            finally:
                if queued:queued.close()
                cleanup(proc)
    # Active connection which never finishes its header still obeys the
    # original 3-second absolute deadline and drains as 408.
    for workers in [1,2]:
        proc=launch(exe,{**env,"TERN_HTTP_GRACEFUL":"1","TERN_HTTP_WORKERS":str(workers)})
        try:
            with connect_accepted(proc,p) as sock:
                sock.sendall(b"GET /metric/42 HTTP/1.1\r\n")
                started=time.monotonic();proc.send_signal(signal.SIGTERM)
                response=read_all(sock);elapsed=time.monotonic()-started
                check(response.startswith(b"HTTP/1.1 408"),response)
                check(0<=elapsed<4.5,elapsed)
            finish(proc,[408])
        finally:cleanup(proc)
    # Natural cap still works when graceful handling is opted in.
    source.write_text(f'use std.http\nfn metric(id:Int)->Int=id\nprint(http.serve_routes({p},1,"GET","/metric",metric))')
    subprocess.run([CLI,"build",source,"-o",exe],check=True)
    for workers in [1,8]:
        proc=launch(exe,{**env,"TERN_HTTP_GRACEFUL":"1","TERN_HTTP_WORKERS":str(workers)})
        try:
            with socket.create_connection(("127.0.0.1",p),timeout=5) as s:
                s.sendall(b"GET /metric/73 HTTP/1.1\r\nHost: localhost\r\n\r\n")
                check(read_all(s).endswith(b"\r\n73"))
            finish(proc,[200],graceful=False)
        finally:cleanup(proc)
    # TLS handshake/read and verification survive shutdown of listening port.
    private=root/"private";private.mkdir(mode=0o700)
    cert=private/"cert.pem";key=private/"key.pem"
    subprocess.run(["openssl","req","-x509","-newkey","ec","-pkeyopt","ec_paramgen_curve:prime256v1","-nodes","-days","1","-subj","/CN=localhost","-addext","subjectAltName=DNS:localhost,IP:127.0.0.1","-keyout",key,"-out",cert],check=True,capture_output=True)
    cert.chmod(0o600);key.chmod(0o600)
    source.write_text(f'use std.http\nfn metric(id:Int)->Int=id\nprint(http.serve_routes_tls({p},100,"GET","/metric",metric))')
    (root/"ternscript.toml").write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{p}"]\nnetwork_tls=true\n')
    subprocess.run([CLI,"build",source,"-o",exe],check=True)
    tlsenv={**env,"TERN_HTTP_GRACEFUL":"1","TERN_HTTP_TLS_CERT_FILE":str(cert),"TERN_HTTP_TLS_KEY_FILE":str(key)}
    ctx=ssl.create_default_context(cafile=str(cert))
    for workers in [1,8]:
        proc=launch(exe,{**tlsenv,"TERN_HTTP_WORKERS":str(workers)})
        try:
            with socket.create_connection(("127.0.0.1",p),timeout=5) as raw,ctx.wrap_socket(raw,server_hostname="localhost") as sock:
                sock.sendall(b"GET /metric/51 HTTP/1.1\r\n")
                proc.send_signal(signal.SIGTERM)
                if workers>1:
                    check(wait_for(lambda:any("stopped accepting" in line for line in proc.lines)),proc.lines)
                    check(refuse(p))
                sock.sendall(b"Host: localhost\r\n\r\n")
                response=read_all(sock)
                check(response.startswith(b"HTTP/1.1 200") and response.endswith(b"\r\n51"),response)
            finish(proc,[200])
        finally:cleanup(proc)
        proc=launch(exe,{**tlsenv,"TERN_HTTP_WORKERS":str(workers)})
        try:
            with connect_accepted(proc,p) as raw:
                started=time.monotonic();proc.send_signal(signal.SIGINT)
                check(raw.recv(64)==b"")
                check(time.monotonic()-started<4.5)
            finish(proc,[0])
        finally:cleanup(proc)
    # A previously accepted authenticated POST is still committed once after
    # stop; unauthorized work on another accepted connection remains denied.
    # Reopen the actual durable store through a new server and verify both.
    store=root/"store";store.mkdir(mode=0o700)
    tokenfile=private/"token";token="a"*64
    tokenfile.write_text(token+"\n");tokenfile.chmod(0o600)
    source.write_text((ROOT/"examples/https_notes/main.tern").read_text().replace("8101",str(p)))
    (root/"ternscript.toml").write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{p}"]\nnetwork_tls=true\nnetwork_bearer=true\ndatabase_store="notes"\n')
    subprocess.run([CLI,"build",source,"-o",exe],check=True)
    secured={**tlsenv,"TERN_HTTP_WORKERS":"2","TERN_HTTP_BEARER_FILE":str(tokenfile),"TERN_ALLOW_DB_STORE":"notes","TERN_DB_STORE_DIR":str(store)}
    proc=launch(exe,secured)
    body=json.dumps({"text":"drained durable note 🌊"}).encode()
    try:
        with socket.create_connection(("127.0.0.1",p),timeout=5) as raw,ctx.wrap_socket(raw,server_hostname="localhost") as good, socket.create_connection(("127.0.0.1",p),timeout=5) as raw2,ctx.wrap_socket(raw2,server_hostname="localhost") as bad:
            good.sendall(f"POST /notes/42 HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {len(body)}\r\n\r\n".encode()+body[:5])
            bad.sendall(b"POST /notes/999 HTTP/1.1\r\n")
            proc.send_signal(signal.SIGTERM)
            check(wait_for(lambda:any("stopped accepting" in line for line in proc.lines)),proc.lines)
            check(refuse(p))
            good.sendall(body[5:])
            bad.sendall(b"Host: localhost\r\nAuthorization: Bearer incorrect\r\nContent-Length: 999999\r\nContent-Type: application/json\r\n\r\n")
            good_response=read_all(good);bad_response=read_all(bad)
            check(good_response.startswith(b"HTTP/1.1 200") and json.loads(good_response.split(b"\r\n\r\n",1)[1])=="drained durable note 🌊",good_response)
            check(bad_response.startswith(b"HTTP/1.1 401"),bad_response)
        finish(proc,[200,401])
        check(token not in "".join(proc.lines) and "drained durable note" not in "".join(proc.lines))
    finally:cleanup(proc)
    proc=launch(exe,secured)
    try:
        for path,expected in [("/count/0",1),("/notes/42","drained durable note 🌊"),("/notes/999","")]:
            conn=http.client.HTTPSConnection("localhost",p,context=ctx,timeout=5)
            try:
                conn.request("GET",path,headers={"Authorization":"Bearer "+token})
                r=conn.getresponse()
                check(r.status==200 and json.loads(r.read())==expected,path)
            finally:conn.close()
        proc.send_signal(signal.SIGINT);finish(proc,[200,200,200])
    finally:cleanup(proc)
    # Actual native ABI caller checks that prior custom process handlers are
    # restored after natural cap, graceful stop, and a repeated serve call.
    c=root/"restore.c"; harness=root/"restore"
    c.write_text(f'''
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
static volatile sig_atomic_t observed_term=0, observed_int=0;
static void prior(int sig) {{ if(sig==SIGTERM) observed_term++; else if(sig==SIGINT) observed_int++; }}
extern int64_t tern_http_serve(int64_t port,const char* body,int64_t max);
int main(void) {{
 struct sigaction sa={{0}};
 sa.sa_handler=prior; sigemptyset(&sa.sa_mask);
 if(sigaction(SIGTERM,&sa,NULL)||sigaction(SIGINT,&sa,NULL)) return 90;
 if(tern_http_serve({p},"ok",1)!=0) return 91;
 raise(SIGTERM);raise(SIGINT);
 if(observed_term!=1||observed_int!=1) return 92;
 if(tern_http_serve({p},"ok",100)!=0) return 93;
 raise(SIGTERM);raise(SIGINT);
 if(observed_term!=2||observed_int!=2) return 94;
 puts("restored"); return 0;
}}''')
    subprocess.run(["cc",str(c),str(CLI.parent/"libtern_http.a"),"-lpthread","-ldl","-lrt","-lm","-o",str(harness)],check=True)
    proc=launch(harness,{**env,"TERN_HTTP_GRACEFUL":"1","TERN_HTTP_WORKERS":"2"})
    try:
        with socket.create_connection(("127.0.0.1",p),timeout=5) as s:
            s.sendall(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n")
            check(read_all(s).endswith(b"\r\nok"))
        check(wait_for(lambda:sum("listening" in line for line in proc.lines)==2),proc.lines)
        proc.send_signal(signal.SIGTERM)
        finish(proc,[200],stdout="restored\n")
    finally:cleanup(proc)
print(f"PASS {checks} actual signal, graceful drain, deadline, cap, TLS and scoped disposition checks")
