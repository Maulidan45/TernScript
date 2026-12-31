#!/usr/bin/env python3
"""Native Windows Firestore emulator REST wire fixture; no real Firebase access."""
import http.server
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import threading
import urllib.parse
from private_windows_fixture import private_acl

assert os.name == "nt"
ROOT = pathlib.Path(__file__).resolve().parents[1]
CLI = pathlib.Path(sys.argv[1]).resolve()
DLL = pathlib.Path(os.environ["TERN_FIRESTORE_CURL_DLL"])
PRIVATE = pathlib.Path(os.environ["TERN_WIN_TEST_PRIVATE_DIR"])
private_acl(DLL)
PROJECT = "demo-ternscript"
BASE = f"projects/{PROJECT}/databases/(default)/documents"
TIME = "2026-01-01T00:00:00Z"
records = {"probe": ({"integerValue":"31"}, TIME)}
requests = []
checks = 0

def check(ok, detail=""):
    global checks
    assert ok, detail
    checks += 1

class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass
    def do_GET(self):
        self.reply()
    def do_POST(self):
        self.reply(json.loads(self.rfile.read(int(self.headers["Content-Length"]))))
    def reply(self, payload=None):
        requests.append((self.command, self.path, payload))
        assert self.headers["Authorization"] == "Bearer owner"
        url = urllib.parse.urlsplit(self.path)
        status = 200
        if url.path == f"/v1/{BASE}:commit":
            assert self.command == "POST" and len(payload["writes"]) == 1
            w = payload["writes"][0]
            name = w["update"]["name"] if "update" in w else w["delete"]
            assert name.startswith(f"{BASE}/scores/")
            key = name.rsplit("/", 1)[1]
            assert w["currentDocument"] == {"updateTime": records[key][1]}
            if "update" in w:
                assert w["updateMask"] == {"fieldPaths":["value"]}
                stamp = "2026-01-01T00:00:01Z"
                records[key] = (w["update"]["fields"]["value"], stamp)
                data = {"commitTime": stamp, "writeResults":[{"updateTime":stamp}]}
            else:
                del records[key]
                data = {"commitTime":TIME,"writeResults":[{}]}
        else:
            assert url.path.startswith(f"/v1/{BASE}/scores")
            if self.command == "POST":
                key = urllib.parse.parse_qs(url.query)["documentId"][0]
                assert key not in records
                records[key] = (payload["fields"]["value"],TIME)
            else:
                key = url.path.rsplit("/",1)[1]
            if key == "redirect":
                status = 302
                data = {}
            elif key in records:
                value, stamp = records[key]
                data = {"name":f"{BASE}/scores/{key}","fields":{"value":value},"createTime":TIME,"updateTime":stamp}
            else:
                status = 404
                data = {"error":{"code":404,"status":"NOT_FOUND","message":"fixture absent"}}
        raw = json.dumps(data).encode()
        self.send_response(status)
        self.send_header("Content-Type","application/json")
        if status == 302:
            self.send_header("Location",f"http://127.0.0.1:{self.server.server_port}/redirected")
        self.send_header("Content-Length",str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)

def run(*args, env=None, ok=True):
    p = subprocess.run([str(x) for x in args],env=env,capture_output=True,text=True,timeout=90,encoding="utf-8",errors="replace")
    check((p.returncode == 0) == ok, (args,p.returncode,p.stdout,p.stderr))
    return p

with http.server.ThreadingHTTPServer(("127.0.0.1",0),Handler) as server, tempfile.TemporaryDirectory(prefix="tern firestore windows ") as raw:
    thread = threading.Thread(target=server.serve_forever,daemon=True)
    thread.start()
    try:
        d = pathlib.Path(raw)
        base = {k:v for k,v in os.environ.items() if not k.upper().startswith(("TERN_FIRESTORE_", "TERN_ALLOW_FIRESTORE", "GOOGLE_", "FIREBASE_"))}
        env = base | {"TERN_FIRESTORE_CURL_DLL":str(DLL),"TERN_FIRESTORE_EMULATOR":"1","TERN_FIRESTORE_PORT":str(server.server_port),"TERN_ALLOW_FIRESTORE_EMULATOR":PROJECT,"TERN_ALLOW_FIRESTORE_WRITE":PROJECT,"TERN_ALLOW_FIRESTORE_DELETE":PROJECT}
        exe = d/"read.exe"
        run(CLI,"build",ROOT/"examples/firestore/main.tern","-o",exe,env=base)
        check(run(exe,env=env).stdout.strip().splitlines()==["31","0"])
        check(run(exe,env=env|{"TERN_ALLOW_FIRESTORE_EMULATOR":"wrong"},ok=False).returncode==72)
        check(run(exe,env=env|{"TERN_FIRESTORE_CURL_DLL":str(d/"libcurl-x64.dll")},ok=False).returncode==72)
        hard = PRIVATE/"alias";hard.mkdir()
        harddll = hard/DLL.name
        # Multiple links must be rejected even with an otherwise valid private ACL.
        os.link(DLL,harddll)
        try:
            check(run(exe,env=env,ok=False).returncode==72)
        finally:
            harddll.unlink()
        mut = d/"mut.exe"
        run(CLI,"build",ROOT/"examples/firestore_mutation/main.tern","-o",mut,env=base)
        count = len(requests)
        check(run(mut,env=env|{"TERN_ALLOW_FIRESTORE_WRITE":"wrong"},ok=False).returncode==72)
        check(len(requests)==count)
        out=run(mut,env=env).stdout.strip().splitlines()
        check(out==["1","1","20","1","1","true","1","1"],out)
        check(set(records)=={"probe"},records)
        red=d/"redirect";red.mkdir()
        (red/"ternscript.toml").write_text(f'[permissions]\ndatabase_firestore_emulator="{PROJECT}"\n')
        (red/"main.tern").write_text(f'use std.db\ndb.firestore_open("{PROJECT}")\nprint(db.firestore_get_int("scores", "redirect"))\n')
        rex=d/"redirect.exe";run(CLI,"build",red/"main.tern","-o",rex,env=base)
        check(run(rex,env=env,ok=False).returncode==72)
        check(not any("/redirected" in path for _,path,_ in requests))
        check(sum(path.endswith("/redirect") for _,path,_ in requests)==1)
        run(CLI,"check",ROOT/"examples/deploy_firestore/server.tern",env=base)
        print(f"PASS {checks} actual Windows Firestore emulator wire, grants, DLL integrity and CAS checks; {len(requests)} fixture requests; no live cloud")
    finally:
        server.shutdown()
        thread.join(5)
