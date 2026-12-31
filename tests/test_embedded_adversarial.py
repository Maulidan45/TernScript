#!/usr/bin/env python3
"""Defensive loopback native embedded-app boundary audit. Synthetic local data only."""
import hashlib
import http.client
import http.server
import json
import os
import pathlib
import socket
import sqlite3
import subprocess
import sys
import tempfile
import threading

ROOT=pathlib.Path(os.environ.get("TERN_AUDIT_SOURCE_ROOT",pathlib.Path(__file__).resolve().parents[1])).resolve()
sys.path.insert(0,str(ROOT/"tests"))
from todo_fixture import CLI,fixture,running
from playwright.sync_api import sync_playwright
CHROME=os.environ["TERN_CHROME_HEADLESS"]
checks=0
def check(ok,detail=None):
 global checks
 assert ok,detail
 checks+=1
def status(port,method,path,headers=None,body=None):
 c=http.client.HTTPConnection("127.0.0.1",port,timeout=5)
 try:
  c.request(method,path,headers=headers or {},body=body)
  r=c.getresponse();return r.status,r.read(),dict(r.headers)
 finally:c.close()
def raw(port,packet):
 with socket.create_connection(("127.0.0.1",port),timeout=5) as s:
  s.sendall(packet);s.shutdown(socket.SHUT_WR)
  data=b""
  try:
   while block:=s.recv(65536):data+=block
  except ConnectionResetError:pass
  first=data.split(b"\r\n",1)[0].split()
  assert len(first)>=2,(packet[:100],data[:100])
  return int(first[1]),data
def request(method,path,lines,body=b""):
 return (f"{method} {path} HTTP/1.1\r\n"+"\r\n".join(lines)+"\r\n\r\n").encode("ascii")+body
with tempfile.TemporaryDirectory(prefix="tern-embedded-audit-") as d:
 root=pathlib.Path(d);project,port,_,store,env=fixture(root/"audit")
 app=root/"native";r=subprocess.run([CLI,"build-app",project,"-o",app],capture_output=True,text=True,timeout=90)
 check(r.returncode==0,r.stderr)
 origin=f"http://127.0.0.1:{port}"; host=f"Host: 127.0.0.1:{port}"
 ori=f"Origin: {origin}";standard=[host,ori,"Content-Type: application/json"]
 payload=json.dumps({"text":"acknowledged synthetic record 🌊"}).encode()
 payload_headers=standard+[f"Content-Length: {len(payload)}"]
 appenv={**env,"TERN_ALLOW_EMBEDDED_UI":"loopback","TERN_HTTP_GRACEFUL":"1","PATH":"/nonexistent"}
 with running([app],appenv,root/"audit.log","listening"):
  code,b,_=status(port,"POST","/todo/1",{"Origin":origin,"Content-Type":"application/json"},payload)
  check(code==200 and json.loads(b)=="acknowledged synthetic record 🌊")
  cases=[
    ("duplicate host",400,request("GET","/",[host,host])),
    ("duplicate case origin",400,request("GET","/",[host,ori,"oRiGiN: "+origin])),
    ("duplicate fetch",400,request("GET","/",[host,"Sec-Fetch-Site: same-origin","sec-fetch-site: cross-site"])),
    ("no host",400,request("GET","/",["X-Test: 1"])),
    ("wrong host",403,request("GET","/",["Host: evil.invalid"])),
    ("wrong port",403,request("GET","/",["Host: 127.0.0.1:1"])),
    ("wrong origin",403,request("GET","/",[host,"Origin: http://evil.invalid"])),
    ("null origin",403,request("GET","/",[host,"Origin: null"])),
    ("different loopback origin",403,request("POST","/todo/1",[host,"Origin: http://127.0.0.1:1","Content-Type: application/json","Content-Length: 2"],b"{}")),
    ("cross site",403,request("GET","/",[host,"Sec-Fetch-Site: cross-site"])),
    ("sibling same-site",403,request("GET","/",[host,"Sec-Fetch-Site: same-site"])),
    ("post missing origin",403,request("POST","/todo/1",[host,"Content-Type: application/json","Content-Length: 2"],b"{}")),
    ("no transfer encoding",400,request("POST","/todo/1",standard+["Transfer-Encoding: chunked"],b"0\r\n\r\n")),
    ("no expect",400,request("POST","/todo/1",standard+["Expect: 100-continue","Content-Length: 2"],b"{}")),
    ("no upgrade",400,request("GET","/",[host,"Upgrade: websocket"])),
    ("duplicate length",400,request("POST","/todo/1",standard+["Content-Length: 2","content-length: 2"],b"{}")),
    ("noncanonical length",400,request("POST","/todo/1",standard+["Content-Length: 02"],b"{}")),
    ("missing length",411,request("POST","/todo/1",standard)),
    ("oversized length",413,request("POST","/todo/1",standard+["Content-Length: 16385"])),
    ("wrong MIME",415,request("POST","/todo/1",[host,ori,"Content-Type: text/plain","Content-Length: 2"],b"{}")),
    ("GET body",400,request("GET","/",[host,"Content-Length: 1"],b"x")),
    ("wrong version",400,request("GET","/",[host]).replace(b"HTTP/1.1",b"HTTP/1.0")),
    ("folded header",400,request("GET","/",[host," X: a"])),
    ("oversized headers",431,request("GET","/",[host,"X-Length: "+"x"*8300])),
    ("traversal",404,request("GET","/../server.tern",[host])),
    ("encoded traversal",404,request("GET","/%2e%2e/server.tern",[host])),
    ("store path",404,request("GET","/store/todos.terndb",[host])),
    ("manifest path",404,request("GET","/ternscript.toml",[host])),
    ("static post",405,request("POST","/app.wasm",payload_headers,payload)),
    ("bad route ID",400,request("GET","/todo/01",[host])),
  ]
  for name,want,packet in cases:
   code,data=raw(port,packet);check(code==want,(name,want,code,data[:300]))
   if code>=400:check(b"acknowledged synthetic record" not in data,name)
  for invalid in (b'{"text":"first","text":"second"}',b'{"text":true}',b'{"text":"x","extra":1}',b'{"text":"\xff"}',b'{'):
   code,_,_=status(port,"POST","/todo/1",{"Origin":origin,"Content-Type":"application/json"},invalid)
   check(code==400,(invalid,code))
  code,b,headers=status(port,"GET","/app.wasm")
  check(code==200 and b.startswith(b"\0asm") and headers.get("Content-Type")=="application/wasm")
  code,b,headers=status(port,"GET","/")
  check(code==200 and "object-src 'none'" in headers["Content-Security-Policy"] and "frame-ancestors 'none'" in headers["Content-Security-Policy"])
  class OtherOrigin(http.server.BaseHTTPRequestHandler):
   def do_GET(self):
    self.send_response(200);self.send_header("Content-Type","text/html");self.end_headers();self.wfile.write(b"<!doctype html><p>synthetic other origin</p>")
   def log_message(self,*args):pass
  server=http.server.ThreadingHTTPServer(("127.0.0.1",0),OtherOrigin);thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start()
  try:
   with sync_playwright() as p:
    browser=p.chromium.launch(executable_path=CHROME,headless=True,chromium_sandbox=True,args=["--disable-background-networking","--disable-component-update"])
    try:
     page=browser.new_page();page.goto(f"http://127.0.0.1:{server.server_port}/",wait_until="load")
     result=page.evaluate("""async origin => {
       let a,b;
       try { await fetch(origin+'/todo/1'); a=true; } catch (_) {a=false;}
       try { await fetch(origin+'/todo/1',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({text:'untrusted mutation'})});b=true;}catch(_){b=false;}
       return [a,b];
     }""",origin)
     check(result==[False,False],result)
    finally:browser.close()
  finally:server.shutdown();server.server_close();thread.join(timeout=3)
  code,b,_=status(port,"GET","/todo/1");check(code==200 and json.loads(b)=="acknowledged synthetic record 🌊")
 data=(store/"todos.terndb").read_bytes()
 check(data[:8]==b"TERNDB1\0" and hashlib.sha256(data[40:]).digest()==data[8:40])
 dbfile=root/"inspect.sqlite";dbfile.write_bytes(data[40:])
 with sqlite3.connect(f"file:{dbfile}?mode=ro",uri=True) as db:
  check(db.execute("pragma integrity_check").fetchone()==("ok",))
  check(db.execute("select id,title,done from todos").fetchall()==[(1,"acknowledged synthetic record 🌊",0)])
print(f"PASS {checks} native embedded adversarial request and real cross-origin browser checks; exact data preserved. Single-operator loopback only.")
