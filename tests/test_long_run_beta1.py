#!/usr/bin/env python3
"""Real loopback request cap and scoped long-run operator opt-in."""
import concurrent.futures
import http.client
import json
import os
import pathlib
import socket
import subprocess
import tempfile
import time

ROOT = pathlib.Path(__file__).resolve().parents[1]
CLI = pathlib.Path(os.environ.get("TERN_TEST_CLI", ROOT / "target/release/ternscript")).resolve()
CHECKS = 0

def check(value, detail=""):
    global CHECKS
    assert value, detail
    CHECKS += 1

def new_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]

def request(port, i):
    c = http.client.HTTPConnection("127.0.0.1", port, timeout=5)
    try:
        c.request("GET", f"/double/{i}")
        r = c.getresponse()
        assert r.status == 200 and json.loads(r.read()) == i * 2, (i, r.status)
    finally:
        c.close()

def program(d, port, budget):
    f = d / f"main-{budget}.tern"
    exe = d / f"app-{budget}"
    f.write_text(f'use std.http\nfn double(id:Int)->Int=id*2\nprint(http.serve_routes({port},{budget},"GET","/double",double))\n')
    (d / "ternscript.toml").write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{port}"]\n')
    subprocess.run([CLI, "build", f, "-o", exe], check=True)
    return exe

def start(exe, env):
    p = subprocess.Popen([exe], env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    assert "listening" in p.stderr.readline(), p.communicate(timeout=5)
    return p

with tempfile.TemporaryDirectory(prefix="tern-long-run-") as tmp:
    d = pathlib.Path(tmp)
    p = new_port()
    exe = program(d, p, 10005)
    # No ambient privileges, including accidental inherited grants.
    base = {"PATH": "/usr/bin:/bin", "TERN_ALLOW_LISTEN": f"127.0.0.1:{p}"}
    for grants in [{}, {"TERN_HTTP_LONG_RUN": "1"}, {"TERN_HTTP_GRACEFUL": "1"},
                   {"TERN_HTTP_LONG_RUN":"01","TERN_HTTP_GRACEFUL":"1"},
                   {"TERN_HTTP_LONG_RUN":"1","TERN_HTTP_GRACEFUL":"true"}]:
        r = subprocess.run([exe], env={**base, **grants}, capture_output=True, text=True, timeout=4)
        check(r.stdout.strip() == "64" and "listening" not in r.stderr, (grants,r))
    grant = {**base, "TERN_HTTP_LONG_RUN":"1", "TERN_HTTP_GRACEFUL":"1"}
    denied = subprocess.run([exe], env={**grant, "TERN_ALLOW_LISTEN":""}, capture_output=True, text=True, timeout=4)
    check(denied.stdout.strip() == "77", denied)
    for workers in (1, 4):
        proc = start(exe,{**grant,"TERN_HTTP_WORKERS":str(workers)})
        begin=time.monotonic()
        try:
            # No readiness connections consume the cap; use the listening log.
            # Exercise exactly the finite application budget, with no restart.
            with concurrent.futures.ThreadPoolExecutor(max_workers=workers) as pool:
                for _ in pool.map(lambda n: request(p,n),range(10005)):
                    CHECKS += 1
            stdout, stderr = proc.communicate(timeout=5)
            check(proc.returncode == 0 and stdout.strip() == "0", (stdout,stderr))
            print(f"PASS workers={workers}: 10005 exact HTTP responses, same process, cap exit; {time.monotonic()-begin:.3f}s",flush=True)
        finally:
            if proc.poll() is None:proc.kill();proc.wait()
    # Old 30-second idle exit no longer applies ONLY in long-run mode.
    proc = start(exe, {**grant,"TERN_HTTP_WORKERS":"4"})
    try:
        request(p,12)
        time.sleep(31)
        check(proc.poll() is None,"long-run service exited at legacy idle limit")
        request(p,13)
        proc.terminate()
        stdout,stderr=proc.communicate(timeout=5)
        check(proc.returncode==0 and stdout.strip()=="0" and "accepted connections drained" in stderr,(stdout,stderr))
    finally:
        if proc.poll() is None:proc.kill();proc.wait()
    upper=program(d,p,500000000)
    proc=start(upper,grant)
    try:
        request(p,30);proc.terminate()
        stdout,stderr=proc.communicate(timeout=5)
        check(proc.returncode==0 and stdout.strip()=="0",(stdout,stderr))
    finally:
        if proc.poll() is None:proc.kill();proc.wait()
    over=program(d,p,500000001)
    r=subprocess.run([over],env=grant,capture_output=True,text=True,timeout=4)
    check(r.stdout.strip()=="64" and "listening" not in r.stderr,r)
    legacy=program(d,p,2)
    proc=start(legacy,grant)
    try:
        request(p,21);request(p,22)
        stdout,stderr=proc.communicate(timeout=5)
        check(proc.returncode==0 and stdout.strip()=="0",(stdout,stderr))
    finally:
        if proc.poll() is None:proc.kill();proc.wait()
print(f"PASS long-run integration: {CHECKS} checks; explicit limits, idle and graceful shutdown")
