#!/usr/bin/env python3
"""Installed compiler generates, builds and runs a real browser app without Node runtime."""
import hashlib
import os
import pathlib
import socket
import subprocess
import sys
import tempfile
import time
from playwright.sync_api import sync_playwright

ROOT = pathlib.Path(__file__).resolve().parents[1]
archive = pathlib.Path(sys.argv[1]).resolve()
chrome = pathlib.Path(os.environ["TERN_CHROME_HEADLESS"]).resolve()
wasm_ld = pathlib.Path(os.environ["TERN_WASM_LD"]).absolute()
checks = 0

def check(ok, detail=None):
    global checks
    assert ok, detail
    checks += 1

def call(*args, env):
    r = subprocess.run([str(a) for a in args], env=env, capture_output=True, text=True, timeout=60)
    check(r.returncode == 0, (args, r.stdout, r.stderr))
    return r.stdout.strip()

with tempfile.TemporaryDirectory(prefix="tern-installed-web-") as d:
    root = pathlib.Path(d).resolve()
    versions = root / "versions"; versions.mkdir(mode=0o700)
    env = {"PATH": "/usr/bin:/bin", "HOME": str(root), "LANG": "C.UTF-8",
           "TERN_WASM_LD": str(wasm_ld)}
    cli = pathlib.Path(call(sys.executable, ROOT / "scripts/install_local.py", archive,
               "--sha256", hashlib.sha256(archive.read_bytes()).hexdigest(), "--root", versions, env=env))
    check(cli.is_file() and (cli.parent / "libtern_full.a").is_file())
    call(cli, "doctor", "--format", "json", env=env)
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0));port = s.getsockname()[1]
    project = root / "project"
    call(cli, "new", project, "--template", "fullstack", "--backend-port", port, env=env)
    binary = root / "native-app"
    call(cli, "build-app", project, "-o", binary, env=env)
    check(binary.read_bytes()[:4] == b"\x7fELF")
    store = root / "store";store.mkdir(mode=0o700)
    origin = f"http://127.0.0.1:{port}"
    note = "Installed TernScript 🌊 <b>literal</b>"
    runenv = {**env, "PATH": "/nonexistent", "TERN_ALLOW_LISTEN": f"127.0.0.1:{port}",
              "TERN_ALLOW_DB_STORE":"notes", "TERN_DB_STORE_DIR":str(store),
              "TERN_ALLOW_EMBEDDED_UI":"loopback", "TERN_HTTP_GRACEFUL":"1"}
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(executable_path=str(chrome), headless=True,
                    chromium_sandbox=True, args=["--disable-background-networking", "--disable-component-update"])
        try:
            for mode in ("write", "read"):
                outfile = root / (mode+".log")
                with outfile.open("w+") as log:
                    proc = subprocess.Popen([binary], env=runenv, stdout=log, stderr=log)
                    try:
                        deadline = time.monotonic()+8
                        while time.monotonic()<deadline:
                            if proc.poll() is not None or "listening" in outfile.read_text():break
                            time.sleep(.03)
                        check(proc.poll() is None and "listening" in outfile.read_text(),outfile.read_text())
                        page=browser.new_page(); errors=[]
                        page.on("pageerror",lambda e:errors.append(str(e)))
                        result=page.goto(origin+"/",wait_until="load",timeout=15000)
                        check(result.status==200)
                        page.locator("#status").filter(has_text="Ready").wait_for(state="visible",timeout=10000)
                        if mode=="write":
                            page.locator("#entry").fill(note);page.locator("#save").click()
                        else:page.locator("#load").click()
                        page.locator("#status").filter(has_text="Note synchronized").wait_for(state="visible",timeout=10000)
                        check(page.locator("#output").inner_text()==note)
                        check(page.locator("#output b").count()==0 and not errors,errors)
                        check(page.request.get(origin+"/app.wasm").status==200)
                        check(page.request.get(origin+"/server.tern").status==404)
                        page.close()
                    finally:
                        if proc.poll() is None:proc.terminate()
                        try:proc.wait(timeout=8)
                        except subprocess.TimeoutExpired:proc.kill();proc.wait()
                    check(proc.returncode==0,outfile.read_text())
        finally:browser.close()
    check((store/"notes.terndb").is_file())
print(f"PASS {checks} installed-compiler fullstack browser operations, native runtime no Node PATH, restart persistence.")
