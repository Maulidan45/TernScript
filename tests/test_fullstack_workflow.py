#!/usr/bin/env python3
"""One new command, one dev command; actual native backend + Wasm on Linux/Windows."""
import hashlib
import http.client
import json
import os
import pathlib
import shutil
import signal
import socket
import subprocess
import tempfile
import time

ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get('TERN_TEST_CLI',ROOT/'target/release'/('ternscript.exe' if os.name=='nt' else 'ternscript'))).resolve()
assert CLI.is_file()
# Keep only explicitly configured toolchain locations; no operator capability
# grants in the one-command path. Existing non-Tern environment is unchanged.
TOOLS={'TERN_CLANG','TERN_WASM_CLANG','TERN_WASM_LD','TERN_NODE','TERN_WIN_CORE_LIB','TERN_WIN_BACKEND_LIB','TERN_FULL_LIB'}
env={k:v for k,v in os.environ.items() if not k.startswith('TERN_') or k in TOOLS}
node=env.get('TERN_NODE','node')
checks=0

def check(ok, detail=''):
    global checks
    assert ok,detail
    checks+=1

def call(cwd,*args,expected=True,extra=None):
    r=subprocess.run([str(CLI),*map(str,args)],cwd=cwd,env={**env,**(extra or {})},capture_output=True,text=True,timeout=45)
    check((r.returncode==0)==expected,(args,r.returncode,r.stdout,r.stderr))
    return r

def free_port():
    with socket.socket() as s:
        s.bind(('127.0.0.1',0));return s.getsockname()[1]

def closed(port):
    try:
        with socket.create_connection(('127.0.0.1',port),timeout=.25):return False
    except OSError:return True

def request(port,path):
    c=http.client.HTTPConnection('127.0.0.1',port,timeout=3)
    try:
        c.request('GET',path);r=c.getresponse();return r.status,r.read()
    finally:c.close()

def hashes(root):
    return {p.relative_to(root).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in root.rglob('*') if p.is_file() and '.tern-dev-store' not in p.parts}

with tempfile.TemporaryDirectory(prefix='tern-one-command-') as d:
    root=pathlib.Path(d).resolve();backend=free_port()
    dev=8098 if backend!=8098 else 8099
    if not closed(dev):dev=free_port()
    check(closed(backend) and closed(dev),'expected unused isolated loopback ports')
    call(root,'new','my-web','--template','fullstack','--backend-port',backend)
    project=root/'my-web';expected={'server.tern','ternscript.toml','ui/main.tern','ui/ternscript.toml','ui/index.html','ui/app.mjs','ui/style.css','ui/contracts.json','README.md','.gitignore','tern-dev.json'}
    before=hashes(project);check(set(before)==expected)
    check(not (project/'.tern-dev-store').exists() and closed(backend),'scaffold must not start a service or database')
    check('name = "my_web"' in (project/'ternscript.toml').read_text())
    call(root,'new','my-web','--template','fullstack',expected=False)
    check(hashes(project)==before)
    marker=project/'tern-dev.json';original=marker.read_bytes()
    marker.write_text(json.dumps({'schema':1,'backend_port':backend,'store':'outside'}))
    bad=call(project,'dev','.','--port',dev,expected=False);check('tern-dev.json' in bad.stderr and not (project/'.tern-dev-store').exists())
    marker.write_bytes(original)
    bad=call(project,'dev','.','--port',dev,expected=False,extra={'TERN_ALLOW_LISTEN':f'127.0.0.1:{backend}'})
    check('explicit TERN_ALLOW_DB_STORE' in bad.stderr and not (project/'.tern-dev-store').exists())
    # Existing insecure directory must be denied, never silently chmod/re-ACL.
    unsafe=project/'.tern-dev-store';unsafe.mkdir(mode=0o755)
    sentinel=unsafe/'keep.txt';sentinel.write_text('keep')
    bad=call(project,'dev','.','--port',dev,expected=False)
    check(sentinel.read_text()=='keep' and not (unsafe/'notes.terndb').exists())
    sentinel.unlink();unsafe.rmdir()
    for mode in ('write','read'):
        log=root/f'{mode}.log'
        args=[str(CLI),'dev','.']
        if dev!=(8099 if backend==8098 else 8098):args.extend(['--port',str(dev)])
        with log.open('w+b') as output:
            kwargs={'creationflags':subprocess.CREATE_NEW_PROCESS_GROUP} if os.name=='nt' else {'start_new_session':True}
            proc=subprocess.Popen(args,cwd=project,env=env,stdout=output,stderr=output,**kwargs)
            try:
                deadline=time.monotonic()+45
                while time.monotonic()<deadline and proc.poll() is None:
                    try:
                        status,body=request(dev,'/')
                        if status==200 and b'Persistent Notes' in body:break
                    except OSError:pass
                    time.sleep(.1)
                else:raise AssertionError(log.read_text(errors='replace'))
                check(request(dev,'/app.wasm')[1][:4]==b'\0asm')
                check(request(dev,'/server.tern')[0]==404)
                check(request(dev,'/tern-dev.json')[0]==404)
                subprocess.run([node,ROOT/'tests/test_dev_ui.mjs',f'http://127.0.0.1:{dev}',mode],env=env,check=True,timeout=20);check(True)
            finally:
                if proc.poll() is None:
                    if os.name=='nt':proc.terminate() # job close kills only the CLI-owned tree
                    else:os.killpg(proc.pid,signal.SIGINT)
                try:proc.wait(timeout=8)
                except subprocess.TimeoutExpired:proc.kill();proc.wait()
                deadline=time.monotonic()+8
                while time.monotonic()<deadline and not(closed(backend) and closed(dev)):time.sleep(.1)
                check(closed(backend) and closed(dev),'orphaned dev/native listener')
        check((project/'.tern-dev-store/notes.terndb').is_file(),'private durable notes snapshot missing')
        check(hashes(project)==before,'dev should not rewrite source or generated contracts')
print(f'PASS {checks} actual {os.name} fullstack project creation, one-command dev, native/Wasm, private durable restart and cleanup checks')
