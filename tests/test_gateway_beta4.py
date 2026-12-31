#!/usr/bin/env python3
"""Isolated loopback security/admission regression against compiled TernScript apps."""
import concurrent.futures as futures
import http.client
import json
import os
import pathlib
import shutil
import socket
import subprocess
import sys
import tempfile
import time

ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get('TERN_TEST_CLI',ROOT/'target/release/ternscript')).resolve()
KEY='a'*64
WRONG='b'*64
checks=0

def check(condition,detail=None):
    global checks
    assert condition,detail
    checks+=1

def port():
    with socket.socket() as s:
        s.bind(('127.0.0.1',0));return s.getsockname()[1]

def request(p,route,key=KEY,body=None):
    conn=http.client.HTTPConnection('127.0.0.1',p,timeout=8)
    h={}
    if key is not None:h['Authorization']='Bearer '+key
    if body is not None:body=json.dumps(body).encode();h['Content-Type']='application/json'
    try:
        conn.request('POST' if body is not None else 'GET',route,body,h)
        r=conn.getresponse();return r.status,r.read()
    finally:conn.close()

def build(td,name,limit,target):
    source=td/(name+'-src');shutil.copytree(ROOT/'examples'/name,source)
    old,cap=(8148,10000) if name=='deploy_preview' else (8100,10000)
    p=port();f=source/'server.tern';original=f.read_text();text=original.replace(f'({old},{cap},',f'({p},{limit},');assert text!=original;f.write_text(text)
    f=source/'ternscript.toml';f.write_text(f.read_text().replace(str(old),str(p)))
    bundle=td/name
    subprocess.run([CLI,'deploy',source,'--target',target,'-o',bundle],check=True,timeout=90)
    return bundle

def start(bundle,store=None):
    p=port();env={'PATH':os.environ['PATH'],'PORT':str(p),'TERN_DEPLOY_BEARER':KEY}
    if store:env['TERN_DEPLOY_STORE_DIR']=str(store)
    child=subprocess.Popen(['node',bundle/'gateway.mjs'],cwd=bundle,env=env,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    for _ in range(100):
        if child.poll() is not None:raise AssertionError(('gateway startup',child.returncode))
        try:
            if request(p,'/healthz',None)==(200,b'OK'):return child,p
        except OSError:pass
        time.sleep(.1)
    child.kill();child.wait();raise AssertionError('gateway readiness timeout')

def stop(child):
    if child.poll() is None:
        child.terminate()
        try:child.wait(timeout=8)
        except subprocess.TimeoutExpired:child.kill();child.wait();raise

def raw(p,head):
    sock=socket.create_connection(('127.0.0.1',p),timeout=8)
    sock.sendall(head);return sock

def response_status(sock):
    with sock.makefile('rb') as f:
        return int(f.readline().split()[1])

def slow(p,key=KEY):
    return raw(p,(f'POST /api/notes/9 HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {key}\r\nContent-Type: application/json\r\nContent-Length: 30\r\n\r\n{{').encode())

with tempfile.TemporaryDirectory(prefix='tern-beta4-') as d:
    td=pathlib.Path(d)
    app=build(td,'deploy_preview',12,'docker');child,p=start(app)
    try:
        # Invalid authentication must never consume the native child's finite budget.
        for i in range(32):check(request(p,'/api/double/21',WRONG)[0]==401,i)
        check(request(p,'/api/double/21')==(200,b'42'))
        check(request(p,'/healthz',None)==(200,b'OK'))
        check(child.poll() is None)
    finally:stop(child)
    notes=build(td,'deploy_notes',4096,'railway');store=td/'store';store.mkdir(mode=0o700);child,p=start(notes,store)
    try:
        # A wrong but well-formed bearer with an unfinished body must be denied immediately.
        t=time.monotonic();s=slow(p,WRONG)
        try:check(response_status(s)==401);check(time.monotonic()-t<2)
        finally:s.close()
        # Body and header framing checks preserve the real app state.
        for header,expected in [('Transfer-Encoding: chunked',400),('Content-Length: 1',400)]:
            s=raw(p,(f'GET /healthz HTTP/1.1\r\nHost: localhost\r\n{header}\r\n\r\n').encode())
            try:check(response_status(s)==expected,header)
            finally:s.close()
        # 32 independently authenticated unfinished body uploads hit the hard slot limit.
        hold=[];start_at=time.monotonic()
        try:
            for _ in range(32):hold.append(slow(p))
            time.sleep(.15)
            check(request(p,'/healthz',None)==(200,b'OK'))
            check(request(p,'/api/count/0')[0]==503)
            time.sleep(1);hold[0].sendall(b' ' )  # activity does not extend absolute deadline
            for s in hold:check(response_status(s)==408)
            check(time.monotonic()-start_at<7,'absolute body timeout not enforced')
        finally:
            for s in hold:s.close()
        check(request(p,'/api/count/0')==(200,b'0'))
        # Disconnect immediately on an authenticated partial body; reclaim slots.
        for _ in range(48):
            s=slow(p);s.close()
        time.sleep(.15)
        check(request(p,'/api/count/0')==(200,b'0'))
        check(request(p,'/api/notes/1',body={'text':'beta4 durable'})==(200,b'"beta4 durable"'))
        check(request(p,'/api/notes/1')==(200,b'"beta4 durable"'))
        def op(i):
            before=time.monotonic();status,body=request(p,'/api/notes/1');return status,body,time.monotonic()-before
        t=time.monotonic()
        with futures.ThreadPoolExecutor(max_workers=12) as pool:results=list(pool.map(op,range(600)))
        elapsed=time.monotonic()-t
        check(all(s==200 and b==b'"beta4 durable"' for s,b,_ in results))
        durations=sorted(t for _,_,t in results)
        print(f'600 actual concurrent SQLite API reads; clients=12; {600/elapsed:.1f} req/s; p95={durations[569]*1000:.2f} ms; zero errors')
    finally:stop(child)
    child,p=start(notes,store)
    try:check(request(p,'/api/notes/1')==(200,b'"beta4 durable"'));check(request(p,'/api/count/0')==(200,b'1'))
    finally:stop(child)
    # A separate synthetic upstream transport fixture exercises malformed or
    # stalled responses that ordinary generated handlers cannot emit. It is
    # not counted as an actual application or database success.
    transport=td/'transport-fixture';shutil.copytree(app,transport)
    config=json.loads((transport/'deployment.json').read_text());native=transport/'app-native';native.unlink()
    native.write_text('#!'+sys.executable+'\n'+f"""import http.server,time
class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self,*args):pass
    def do_GET(self):
        if self.path=='/health':
            self.send_response(200);self.send_header('Content-Type','text/plain; charset=utf-8');self.send_header('Content-Length','2');self.end_headers();self.wfile.write(b'OK');return
        data=b'6' if self.path=='/double/3' else b'x'*70000 if self.path=='/double/2' else b'1234567890'
        self.send_response(200);self.send_header('Content-Type','application/json');self.send_header('Content-Length',str(len(data)));self.end_headers()
        try:
            if self.path=='/double/1':
                for b in data:self.wfile.write(bytes([b]));self.wfile.flush();time.sleep(1)
            else:self.wfile.write(data);self.wfile.flush()
        except (BrokenPipeError,ConnectionResetError):pass
http.server.ThreadingHTTPServer(('127.0.0.1',{config['port']}),Handler).serve_forever()
""");native.chmod(0o700)
    child,p=start(transport)
    try:
        before=time.monotonic();check(request(p,'/api/double/1')==(502,b'Backend unavailable'));check(4.5<=time.monotonic()-before<7,'upstream absolute deadline')
        check(request(p,'/api/double/2')==(502,b'Backend unavailable'))
        check(request(p,'/api/double/3')==(200,b'6'))
    finally:stop(child)
print(f'PASS {checks} deployment gateway security, body/upstream deadlines and SQLite persistence assertions (transport fixture separately exercised)')
