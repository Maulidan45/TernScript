#!/usr/bin/env python3
"""Real generated full-stack starter, untouched assets, Chrome and durable restart."""
import importlib.metadata
import os,pathlib,socket,subprocess,tempfile
from playwright.sync_api import sync_playwright
from todo_fixture import CLI,BASE,running
CHROME=os.environ.get("TERN_CHROME_HEADLESS")
if not CHROME:raise SystemExit("Set TERN_CHROME_HEADLESS to trusted local Chrome headless shell")
CHROME=str(pathlib.Path(CHROME).resolve(strict=True))
checks=0
def check(ok,detail=None):
    global checks
    assert ok,detail
    checks+=1
def port():
    with socket.socket() as s:
        s.bind(("127.0.0.1",0));return s.getsockname()[1]
def snapshot(path):
    return {str(p.relative_to(path)):p.read_bytes() for p in path.rglob("*") if p.is_file() and "store" not in p.relative_to(path).parts}
with tempfile.TemporaryDirectory() as tmp:
    root=pathlib.Path(tmp);project=root/"new-app";backend=port();dev=port()
    while dev==backend:dev=port()
    subprocess.run([CLI,"new",project,"--template","fullstack","--backend-port",str(backend)],check=True)
    before=snapshot(project);store=project/"store";store.mkdir(mode=0o700)
    env={**BASE,"TERN_ALLOW_LISTEN":f"127.0.0.1:{backend}","TERN_ALLOW_DB_STORE":"notes","TERN_DB_STORE_DIR":str(store)}
    cache=root/"cache";cache.mkdir()
    print("Browser:",subprocess.check_output([CHROME,"--version"],text=True).strip(),"Playwright",importlib.metadata.version("playwright"),flush=True)
    note="My generated app 🌊 <img src=x onerror=alert(1)> O'Reilly"
    origin=f"http://127.0.0.1:{dev}"
    for mode in ["write","read"]:
        with running([CLI,"dev",project,"--port",str(dev)],env,root/f"{mode}.log",origin):
            with sync_playwright() as p:
                browser=p.chromium.launch(executable_path=CHROME,headless=True,chromium_sandbox=True,args=["--disable-background-networking","--disable-component-update","--disable-sync"],env={**BASE,"XDG_CACHE_HOME":str(cache)})
                try:
                    page=browser.new_page(viewport={"width":980,"height":780})
                    errors=[];page.on("pageerror",lambda e:errors.append(str(e)))
                    resp=page.goto(origin+"/",wait_until="load",timeout=15000)
                    check(resp.status==200 and "'wasm-unsafe-eval'" in resp.headers["content-security-policy"] and "'unsafe-eval'" not in resp.headers["content-security-policy"])
                    page.locator("#status").filter(has_text="Ready").wait_for(state="visible",timeout=8000)
                    check(page.locator("#title").inner_text()=="TernScript — Persistent Notes")
                    if mode=="write":
                        page.locator("#entry").fill(note);page.locator("#save").click()
                    else:page.locator("#load").click()
                    page.locator("#status").filter(has_text="Note synchronized").wait_for(state="visible",timeout=8000)
                    check(page.locator("#output").inner_text()==note)
                    check(page.locator("#output img").count()==0 and page.locator("#save").is_enabled() and page.locator("#load").is_enabled())
                    check(page.request.get(origin+"/server.tern").status==404)
                    check(page.request.get(origin+"/store/notes.terndb").status==404)
                    check(not errors,errors)
                    print("Generated full-stack starter:",mode,"actual Chrome/typed Wasm/native SQLite PASS",flush=True)
                finally:browser.close()
        check(snapshot(project)==before)
    check(any(store.iterdir()))
print(f"PASS {checks} actual Chrome generated full-stack starter assertions; no modified app code")
