#!/usr/bin/env python3
"""Actual loopback HTTP traffic, permission denial and request cap."""
import os, pathlib, socket, subprocess, tempfile, time, urllib.request, urllib.error
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
with socket.socket() as sock:
    sock.bind(("127.0.0.1",0));port=sock.getsockname()[1]
with tempfile.TemporaryDirectory() as td:
    d=pathlib.Path(td);src=d/"main.tern";exe=d/"server"
    src.write_text(f'use std.http\nprint(http.serve({port}, "Hello TernWeb", 4))\n')
    (d/"ternscript.toml").write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{port}"]\n')
    subprocess.run([CLI,"build",src,"-o",exe],check=True)
    env=os.environ.copy();env.pop("TERN_ALLOW_LISTEN",None)
    denied=subprocess.run([exe],env=env,capture_output=True,text=True,timeout=3)
    assert denied.stdout=="77\n" and "TERN-R0102" in denied.stderr,denied
    env["TERN_ALLOW_LISTEN"]=f"127.0.0.1:{port}"
    server=subprocess.Popen([exe],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
    try:
        line=server.stderr.readline()
        assert "listening" in line,line
        def get(path,method="GET"):
            request=urllib.request.Request(f"http://127.0.0.1:{port}{path}",method=method)
            try:response=urllib.request.urlopen(request,timeout=3)
            except urllib.error.HTTPError as e:response=e
            with response:return response.code,response.read().decode(),response.headers
        status,body,headers=get("/")
        assert (status,body)==(200,"Hello TernWeb") and headers["X-Content-Type-Options"]=="nosniff"
        assert get("/health")[:2]==(200,"OK")
        assert get("/missing")[:2]==(404,"Not found")
        assert get("/","POST")[:2]==(405,"Method not allowed")
        out,err=server.communicate(timeout=4)
        assert server.returncode==0 and out=="0\n",(out,err)
        print(f"HTTP: denied without permission; 4 actual HTTP responses correct; request cap and shutdown verified; executable {exe.stat().st_size} bytes.")
    finally:
        if server.poll() is None:server.kill();server.wait()
with tempfile.TemporaryDirectory() as td:
    d=pathlib.Path(td);src=d/"main.tern";exe=d/"server"
    src.write_text('use std.http\nfn serve(p:Int)->Int=http.serve(p,"test",1)\nprint(serve(9090))\n')
    (d/"ternscript.toml").write_text('[permissions]\nnetwork_listen=["127.0.0.1:8088"]\n')
    subprocess.run([CLI,"build",src,"-o",exe],check=True)
    env=os.environ.copy();env["TERN_ALLOW_LISTEN"]="127.0.0.1:9090"
    r=subprocess.run([exe],env=env,capture_output=True,text=True,timeout=3)
    assert r.stdout=="77\n" and "TERN-R0104" in r.stderr,r
print("HTTP: compiled manifest denies dynamic undeclared port even with matching operator grant.")
with socket.socket() as sock:
    sock.bind(("127.0.0.1",0));port=sock.getsockname()[1]
with tempfile.TemporaryDirectory() as td:
    d=pathlib.Path(td);src=d/"main.tern";exe=d/"route"
    src.write_text(f'use std.http\nuse std.db\nfn page()->String{{if db.query("SELECT 42")==42{{return "typed callback"}}\nreturn "bad"}}\nprint(http.serve_route({port},"/page",page,2))')
    (d/"ternscript.toml").write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{port}"]\ndatabase_memory=true\n')
    subprocess.run([CLI,"build",src,"-o",exe],check=True)
    env=os.environ.copy();env["TERN_ALLOW_LISTEN"]=f"127.0.0.1:{port}";env["TERN_ALLOW_DB"]="memory"
    server=subprocess.Popen([exe],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
    try:
        assert "listening" in server.stderr.readline()
        with urllib.request.urlopen(f"http://127.0.0.1:{port}/page",timeout=3) as r:assert r.read()==b"typed callback"
        with urllib.request.urlopen(f"http://127.0.0.1:{port}/health",timeout=3) as r:assert r.read()==b"OK"
        out,err=server.communicate(timeout=4)
        assert server.returncode==0 and out=="0\n",(out,err)
    finally:
        if server.poll() is None:server.kill();server.wait()
print("HTTP: real typed TernScript route callback calls SQLite, responds correctly, and exits at request cap.")
with socket.socket() as sock:
    sock.bind(("127.0.0.1",0));port=sock.getsockname()[1]
with tempfile.TemporaryDirectory() as td:
    import json
    d=pathlib.Path(td);src=d/"main.tern";exe=d/"api"
    src.write_text(f'use std.http\nfn item(id:Int)->Response{{if id==0{{return http.json(404,"\\"missing\\"")}}\nif id==9{{return http.json(200,"bad json")}}\nif id==10{{return http.json_int(201,id)}}\nreturn http.json_object_int(200,"item",id)}}\nprint(http.serve_api({port},"/items",item,8))')
    (d/"ternscript.toml").write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{port}"]\n')
    subprocess.run([CLI,"build",src,"-o",exe],check=True)
    env=os.environ.copy();env["TERN_ALLOW_LISTEN"]=f"127.0.0.1:{port}"
    server=subprocess.Popen([exe],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
    try:
        assert "listening" in server.stderr.readline()
        def get(path,method="GET"):
            request=urllib.request.Request(f"http://127.0.0.1:{port}{path}",method=method)
            try:r=urllib.request.urlopen(request,timeout=3)
            except urllib.error.HTTPError as e:r=e
            with r:return r.code,r.read().decode(),r.headers.get("Content-Type")
        r=get("/items/42");assert r[0]==200 and json.loads(r[1])=={"item":42} and r[2]=="application/json",r
        r=get("/items/0");assert r[0]==404 and json.loads(r[1])=="missing",r
        r=get("/items/9");assert r[0]==500 and r[2].startswith("text/plain"),r
        r=get("/items/10");assert r[0]==201 and json.loads(r[1])==10,r
        assert get("/items/not-a-number")[0]==400
        assert get("/items/9223372036854775808")[0]==400
        assert get("/other")[0]==404
        assert get("/items/42","POST")[0]==405
        out,err=server.communicate(timeout=4);assert server.returncode==0 and out=="0\n",(out,err)
    finally:
        if server.poll() is None:server.kill();server.wait()
print("HTTP: typed numeric path parameter, dynamic JSON object/scalar, status, malformed JSON rejection, path bounds and methods verified.")
