#!/usr/bin/env python3
"""Run an actual Docker starter, synthetic credentials, loopback ingress only."""
import argparse
import concurrent.futures
import http.client
import json
import os
import pathlib
import subprocess
import tempfile
import time
import uuid
import zipfile

p=argparse.ArgumentParser(description=__doc__);p.add_argument('starter',type=pathlib.Path);p.add_argument('--notes',action='store_true');a=p.parse_args()
key='a'*64
suffix=uuid.uuid4().hex[:12];image='tern-beta3-test:'+suffix;volume='tern-beta3-test-'+suffix
container=None

def run(*args,ok=True):
    r=subprocess.run(['docker',*args],text=True,capture_output=True,timeout=900)
    if ok and r.returncode: raise AssertionError((args,r.returncode,r.stdout[-4000:],r.stderr[-4000:]))
    return r.stdout.strip()

def request(port,method,path,body=None,auth=None):
    h={}
    if auth:h['Authorization']='Bearer '+auth
    if body is not None:h['Content-Type']='application/json';body=json.dumps(body).encode()
    c=http.client.HTTPConnection('127.0.0.1',port,timeout=3)
    try:
        c.request(method,path,body,h);r=c.getresponse();return r.status,r.read()
    finally:c.close()

def start():
    global container
    args=['run','-d','--rm','--name',f'tern-beta3-{suffix}','-p','127.0.0.1::8080' if a.notes else '127.0.0.1::80', '-e','TERN_DEPLOY_BEARER='+key,'-e','TERN_DEPLOY_TLS_TERMINATED=1']
    if a.notes:args+=['-v',volume+':/data','-e','TERN_DEPLOY_STORE_DIR=/data']
    container=run(*args,image)
    port=int(run('port',container,'8080/tcp' if a.notes else '80/tcp').rsplit(':',1)[1])
    for _ in range(100):
        try:
            if request(port,'GET','/healthz')[0]==200:return port
        except OSError:pass
        time.sleep(.1)
    raise AssertionError(run('logs',container,ok=False))

def stop():
    global container
    if container:run('stop',container,ok=False);container=None

try:
    with tempfile.TemporaryDirectory(prefix='tern-docker-') as d:
        dest=pathlib.Path(d)
        with zipfile.ZipFile(a.starter) as z:
            assert all(not pathlib.PurePosixPath(n).is_absolute() and '..' not in pathlib.PurePosixPath(n).parts for n in z.namelist())
            z.extractall(dest)
        run('build','--tag',image,str(dest))
        assert json.loads(run('image','inspect',image))[0]['Config']['User']=='tern'
        assert run('run','--rm','--entrypoint','sh',image,'-c','test "$(id -u)" = 10001 && ! command -v rustc && ! command -v clang && ! ldd /app/app-native | grep -i llvm && echo verified')=='verified'
        if a.notes:
            run('volume','create',volume)
            run('run','--rm','--user','0','-v',volume+':/data','--entrypoint','sh',image,'-c','chown 10001:10001 /data && chmod 0700 /data')
        port=start()
        assert request(port,'GET','/')[0]==200
        assert request(port,'GET','/app.wasm')[1][:4]==b'\0asm'
        if a.notes:
            assert request(port,'POST','/api/notes/42',{'text':'test beta5'},auth=key)[0]==200
            assert request(port,'GET','/api/notes/42',auth='b'*64)[0]==401
            stop();port=start()
            status,body=request(port,'GET','/api/notes/42',auth=key)
            assert status==200 and json.loads(body)=='test beta5'
            # Actual whole service includes Node gateway, native backend and SQLite.
            # Load generation is outside the container/cgroup; peak includes cache
            # and any measurement subprocess, not simply native process RSS.
            def read_one(_):
                t=time.perf_counter();status,body=request(port,'GET','/api/notes/42',auth=key)
                assert status==200 and json.loads(body)=='test beta5'
                return (time.perf_counter()-t)*1000
            started=time.perf_counter()
            with concurrent.futures.ThreadPoolExecutor(max_workers=12) as pool:
                times=sorted(pool.map(read_one,range(600)))
            elapsed=time.perf_counter()-started
            peak=run('exec',container,'sh','-c','cat /sys/fs/cgroup/memory.peak 2>/dev/null || cat /sys/fs/cgroup/memory/memory.max_usage_in_bytes 2>/dev/null || echo unavailable')
            current=run('exec',container,'sh','-c','cat /sys/fs/cgroup/memory.current 2>/dev/null || cat /sys/fs/cgroup/memory/memory.usage_in_bytes 2>/dev/null || echo unavailable')
            print('PASS 600 actual Docker SQLite reads, 12 concurrent clients, zero errors; '
                  f'{600/elapsed:.1f} req/s, p95 {times[569]:.2f} ms; service cgroup peak={peak} bytes current={current} bytes (includes cache; not backend RSS)')
        else:
            assert request(port,'GET','/api/double/21',auth=key)==(200,b'42')
            assert request(port,'GET','/api/double/21')[0]==401
        print('PASS real Docker container: nonroot UID 10001, no compiler/LLVM linkage, native API, Wasm, bearer' + (', persistent SQLite restart' if a.notes else ''))
finally:
    stop()
    if a.notes:run('volume','rm',volume,ok=False)
    run('image','rm',image,ok=False)
