#!/usr/bin/env python3
"""Actual native Windows NTFS snapshot contention and substitution regression.

Run inside a trusted configured local Windows toolchain environment. Set
TERN_TEST_CLI to the installed candidate compiler and optionally set
TERN_WIN_BACKEND_LIB to the exact trusted candidate runtime. This test uses
only an isolated synthetic project, local loopback, and an owner-held handle.
The final deliberate substitution must be refused with no data changed.
"""
import concurrent.futures
import ctypes
from ctypes import wintypes
import http.client
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import time

if os.name != "nt":
    raise SystemExit("Windows native required")
root = Path(__file__).resolve().parents[1]
cli = Path(os.environ.get("TERN_TEST_CLI", root/"target/release/ternscript.exe")).resolve()
if not cli.is_file():
    raise SystemExit("Missing trusted TernScript compiler")
env = {
    k:v for k,v in os.environ.items()
    if not k.startswith("TERN_") or k in {
        "TERN_CLANG", "TERN_WASM_CLANG", "TERN_WASM_LD", "TERN_NODE",
        "TERN_WIN_CORE_LIB", "TERN_WIN_BACKEND_LIB"
    }
}
env.update(TERN_TEST_CLI=str(cli), PYTHONIOENCODING="utf-8")

def run(args, cwd):
    subprocess.run([str(x) for x in args], cwd=cwd, env=env, check=True, timeout=90)

def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]

# A real owner-held Windows read handle deliberately denies FILE_SHARE_DELETE.
# It stays open until the repair explicitly records contention, then releases.
kernel = ctypes.WinDLL("kernel32", use_last_error=True)
kernel.CreateFileW.argtypes = [wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD, ctypes.c_void_p, wintypes.DWORD, wintypes.DWORD, wintypes.HANDLE]
kernel.CreateFileW.restype = wintypes.HANDLE
kernel.CloseHandle.argtypes = [wintypes.HANDLE]
kernel.CloseHandle.restype = wintypes.BOOL
INVALID_HANDLE_VALUE = ctypes.c_void_p(-1).value

def lock_snapshot(path):
    # GENERIC_READ, FILE_SHARE_READ only, OPEN_EXISTING, OPEN_REPARSE_POINT
    h = kernel.CreateFileW(str(path), 0x80000000, 1, None, 3, 0x00200000, None)
    if h == INVALID_HANDLE_VALUE:
        raise ctypes.WinError(ctypes.get_last_error())
    return h

with tempfile.TemporaryDirectory(prefix="tern-rc1-contention-") as raw:
    work = Path(raw)
    backend, dev = free_port(), free_port()
    while backend == dev:
        dev = free_port()
    run([cli,"new","probe","--template","fullstack","--backend-port",backend],work)
    project=work/"probe"
    snapshot=project/".tern-dev-store"/"notes.terndb"
    log=work/"dev.log"
    origin=f"http://127.0.0.1:{dev}"
    def req(method, path, note=None):
        c=http.client.HTTPConnection("127.0.0.1",dev,timeout=8)
        try:
            headers={"Origin":origin,"Accept":"application/json"}
            body=None
            if method=="POST":
                body=json.dumps({"text":note},ensure_ascii=False).encode("utf-8")
                headers["Content-Type"]="application/json"
            c.request(method,path,body=body,headers=headers)
            r=c.getresponse()
            return r.status,r.read()
        finally:
            c.close()
    with log.open("w+b") as fd:
        proc=subprocess.Popen([str(cli),"dev",".","--port",str(dev)],cwd=project,env=env,stdout=fd,stderr=fd,creationflags=subprocess.CREATE_NEW_PROCESS_GROUP)
        try:
            until=time.monotonic()+45
            while time.monotonic()<until and proc.poll() is None:
                try:
                    status,body=req("GET","/")
                    if status==200 and b"Persistent Notes" in body:
                        break
                except OSError:
                    pass
                time.sleep(.1)
            else:
                raise RuntimeError("dev did not start")
            initial="Synthetic initial note"
            status,body=req("POST","/notes/42",initial)
            assert status==200 and json.loads(body)==initial and snapshot.is_file()
            for i in range(3):
                marker="TERN-SNAPSHOT: atomic rename contention"
                baseline=log.read_text(encoding="utf-8",errors="replace").count(marker)
                message=f"Contention recovery test {i+1}"
                handle=lock_snapshot(snapshot)
                with concurrent.futures.ThreadPoolExecutor(max_workers=1) as pool:
                    future=pool.submit(req,"POST","/notes/42",message)
                    observed=False
                    try:
                        until=time.monotonic()+2
                        while time.monotonic()<until and not future.done():
                            if log.read_text(encoding="utf-8",errors="replace").count(marker)>baseline:
                                observed=True
                                break
                            time.sleep(.005)
                    finally:
                        if not kernel.CloseHandle(handle):
                            raise ctypes.WinError(ctypes.get_last_error())
                    status,body=future.result(timeout=10)
                assert observed, "read handle did not induce verifiable rename contention"
                assert status==200 and json.loads(body)==message,(status,body)
                status,body=req("GET","/notes/42")
                assert status==200 and json.loads(body)==message,(status,body)
                print(f"CONTENTION {i+1}/3 PASS (retry observed, exact readback)",flush=True)
            # Replace only this test's snapshot with an identical-byte object.
            # The app must not accept the new identity even though the bytes
            # are identical and the inherited ACL is private.
            before=snapshot.read_bytes()
            original=snapshot.with_name("original-snapshot-test-only")
            snapshot.rename(original)
            snapshot.write_bytes(before)
            try:
                status,_=req("POST","/notes/42","must NOT be committed")
                assert status!=200,"substituted snapshot was accepted"
            except (OSError,http.client.HTTPException):
                pass
            proc.wait(timeout=10)
            assert proc.returncode!=0,"backend did not fail closed"
            assert snapshot.read_bytes()==before and original.read_bytes()==before
            assert "file ID differs; refusing" in log.read_text(encoding="utf-8",errors="replace")
            print("IDENTITY SUBSTITUTION PASS (expected denial; no file changed)",flush=True)
        finally:
            if proc.poll() is None:
                proc.terminate()
            try:
                proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait()
            fd.flush()
            fd.seek(0)
            print("CONTENTION LOG:",fd.read().decode("utf-8",errors="replace"),flush=True)
    # Original suite already checks successful durable restart and cleanup.
print("REPAIR CANDIDATE PASS: 3 observed contention recoveries + substitution denied",flush=True)
