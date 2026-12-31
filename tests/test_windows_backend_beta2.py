#!/usr/bin/env python3
"""Actual Windows x64 HTTP + SQLite memory + TLS RESP fixture; no WSL."""
import hashlib
import http.client
import json
import os
import pathlib
import socket
import ssl
import subprocess
import sys
import tempfile
import threading
import time
from private_windows_fixture import private_acl

assert os.name == "nt", "actual native Windows required"
ROOT = pathlib.Path(__file__).resolve().parents[1]
CLI = pathlib.Path(sys.argv[1]).resolve()
PRIVATE = pathlib.Path(os.environ["TERN_WIN_TEST_PRIVATE_DIR"])
OPENSSL = os.environ.get("TERN_OPENSSL", "openssl")
CHECKS=0

def check(ok, detail=""):
    global CHECKS
    assert ok, detail
    CHECKS+=1

def run(*args, env=None, ok=True):
    p=subprocess.run([str(x) for x in args],env=env,capture_output=True,text=True,timeout=90,encoding="utf-8",errors="replace")
    check((p.returncode==0)==ok,(args,p.returncode,p.stdout,p.stderr))
    return p

def new_port():
    with socket.socket() as s:s.bind(("127.0.0.1",0));return s.getsockname()[1]

def wait_listen(proc,log):
    end=time.monotonic()+15
    while time.monotonic()<end and proc.poll() is None:
        if "listening" in log.read_text(errors="replace"):return
        time.sleep(.05)
    raise AssertionError(("server not listening",proc.poll(),log.read_text(errors="replace")))

def request_http(port,path,token=None):
    c=http.client.HTTPConnection("127.0.0.1",port,timeout=6)
    try:
        c.request("GET",path,headers={} if token is None else {"Authorization":"Bearer "+token})
        r=c.getresponse();return r.status,r.read()
    finally:c.close()

def clean():
    return {k:v for k,v in os.environ.items() if not k.upper().startswith(("TERN_ALLOW_","TERN_HTTP_","TERN_REDIS_","REDIS"))}

# Python TLS wire fixture validates exact client RESP framing, ACL username,
# synthetic password, namespaced keys, integer responses, and TLS certificate
# verification. It is not a live Redis server certification on Windows.
def make_cert(d):
    ca=d/"ca.pem";cak=d/"ca.key";crt=d/"localhost.pem";key=d/"localhost.key";csr=d/"localhost.csr";ext=d/"leaf.txt"
    run(OPENSSL,"req","-x509","-newkey","rsa:2048","-nodes","-keyout",cak,"-out",ca,"-days","1","-subj","/CN=TernBetaTestCA","-addext","basicConstraints=critical,CA:TRUE")
    run(OPENSSL,"req","-new","-newkey","rsa:2048","-nodes","-keyout",key,"-out",csr,"-subj","/CN=localhost")
    ext.write_text("basicConstraints=critical,CA:FALSE\nsubjectAltName=DNS:localhost\nextendedKeyUsage=serverAuth\n")
    run(OPENSSL,"x509","-req","-in",csr,"-CA",ca,"-CAkey",cak,"-CAcreateserial","-out",crt,"-days","1","-extfile",ext)
    return ca,crt,key

def redis_fixture(ca,crt,key,secret):
    ready=threading.Event();result={"commands":[],"errors":[]}
    context=ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER);context.load_cert_chain(crt,key)
    listen=socket.socket();listen.bind(("127.0.0.1",0));listen.listen(1);listen.settimeout(12)
    port=listen.getsockname()[1]
    def server():
        ready.set()
        try:
            with listen:
                conn,_=listen.accept()
                with context.wrap_socket(conn,server_side=True) as tls:
                    tls.settimeout(3)
                    f=tls.makefile("rb")
                    for expected,response in (
                        ([b"AUTH",b"fixture",secret],b"+OK\r\n"),
                        ([b"SET",b"cache:score",b"42"],b"+OK\r\n"),
                        ([b"GET",b"cache:score"],b"$2\r\n42\r\n"),
                        ([b"EXISTS",b"cache:score"],b":1\r\n"),
                    ):
                        n=int(f.readline()[1:])
                        args=[]
                        for _ in range(n):
                            size=int(f.readline()[1:]);args.append(f.read(size));assert f.read(2)==b"\r\n"
                        assert args==expected,(args,expected)
                        result["commands"].append(args[0].decode())
                        tls.sendall(response)
        except BaseException as e:result["errors"].append(repr(e))
    thread=threading.Thread(target=server,daemon=True);thread.start();assert ready.wait(5)
    return port,thread,result

with tempfile.TemporaryDirectory(prefix="tern beta2 windows ") as raw:
    root=pathlib.Path(raw)
    base=clean()
    # Existing SQLite CPU, SQL and memory limits apply unchanged.
    sql=ROOT/"examples/terndb/main.tern"; out=root/"sqlite.exe"
    run(CLI,"build",sql,"-o",out,env=base)
    check(run(out,env={**base,"TERN_ALLOW_DB":"memory"}).stdout.strip().splitlines()==["60","1"])
    check(run(out,env=base,ok=False).returncode==72)
    denial=root/"denial";denial.mkdir()
    (denial/"ternscript.toml").write_text('[permissions]\ndatabase_memory=true\n')
    (denial/"main.tern").write_text('use std.db\ndb.exec("ATTACH DATABASE \'bad.sqlite\' AS bad")\n')
    de=denial/"deny.exe";run(CLI,"build",denial/"main.tern","-o",de,env=base)
    check(run(de,env={**base,"TERN_ALLOW_DB":"memory"},ok=False).returncode==72)
    check(not (denial/"bad.sqlite").exists())
    # Plaintext loopback bearer gate + SQLite in the same native executable.
    port=new_port();proj=root/"web";proj.mkdir()
    text=f'''use std.db
use std.http
db.exec("CREATE TABLE scores(value INTEGER)")
db.bind_int("INSERT INTO scores(value) VALUES (?)",42)
fn value(id:Int)->Int=db.query_int("SELECT count(*) FROM scores WHERE value=?",id)
print(http.serve_routes_auth({port},3,"GET","/value",value))
'''
    (proj/"main.tern").write_text(text)
    (proj/"ternscript.toml").write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{port}"]\nnetwork_bearer=true\ndatabase_memory=true\n')
    exe=proj/"web.exe";run(CLI,"build",proj/"main.tern","-o",exe,env=base)
    key=PRIVATE/"bearer.txt";key.write_bytes(b"a"*64);private_acl(key)
    probe=os.environ.get("TERN_WIN_PRIVATE_PROBE")
    if probe:run(probe,key,env=base)
    granted={**base,"TERN_ALLOW_DB":"memory","TERN_ALLOW_LISTEN":f"127.0.0.1:{port}","TERN_HTTP_BEARER_FILE":str(key)}
    # Missing or malformed grants, private-file link denial, no public bind.
    p=run(exe,env={**granted,"TERN_ALLOW_LISTEN":""});check(p.stdout.strip()=="77",p)
    p=run(exe,env={**granted,"TERN_HTTP_BEARER_FILE":""});check(p.stdout.strip()=="77",p)
    link=PRIVATE/"bearer-link.txt";os.link(key,link)
    p=run(exe,env=granted);check(p.stdout.strip()=="77",p);link.unlink()
    log=proj/"server.log"
    with log.open("w",encoding="utf-8") as outlog:
        proc=subprocess.Popen([exe],env=granted,stdout=outlog,stderr=outlog)
        try:
            wait_listen(proc,log)
            check(request_http(port,"/value/42")[0]==401)
            check(request_http(port,"/value/42","b"*64)[0]==401)
            check(request_http(port,"/value/42","a"*64)==(200,b"1"))
            check(proc.wait(timeout=8)==0)
        finally:
            if proc.poll() is None:proc.kill();proc.wait()
    # Existing Redis protocol client with private credential reader.
    redis=ROOT/"examples/redis/main.tern";rx=root/"redis.exe"
    run(CLI,"build",redis,"-o",rx,env=base)
    secret=b"synthetic-beta2-test";pw=PRIVATE/"password.txt";pw.write_bytes(secret);private_acl(pw)
    ca,crt,key=make_cert(PRIVATE);private_acl(ca)
    port,thread,res=redis_fixture(ca,crt,key,secret)
    env={**base,"TERN_ALLOW_REDIS":"cache","TERN_REDIS_PORT":str(port),
         "TERN_REDIS_USER":"fixture","TERN_REDIS_PASSWORD_FILE":str(pw),"TERN_REDIS_CA_FILE":str(ca)}
    check(run(rx,env={**env,"TERN_ALLOW_REDIS":"wrong"},ok=False).returncode==72)
    check(run(rx,env={**env,"TERN_REDIS_PASSWORD_FILE":str(root/"missing")},ok=False).returncode==72)
    p=run(rx,env=env);check(p.stdout.strip().splitlines()==["42","1"],p)
    thread.join(timeout=8)
    check(not thread.is_alive() and not res["errors"] and res["commands"]==["AUTH","SET","GET","EXISTS"],res)
    # Unported filesystem reads stay fail closed.
    for source in ["examples/file_processing/main.tern"]:
        p=run(CLI,"check",ROOT/source,env=base,ok=False)
        check("TERN-E0601" in p.stderr,p)
print(f"PASS {CHECKS} actual Windows native backend, SQLite memory, Redis TLS wire fixture and security checks")
