#!/usr/bin/env python3
"""Real browser mixed Wasm notes and native SSR navigation under separate CSPs."""
import importlib.metadata,os,pathlib,subprocess,tempfile
from playwright.sync_api import sync_playwright
from hybrid_fixture import CLI,BASE,fixture,running,snapshot
CHROME=os.environ.get("TERN_CHROME_HEADLESS")
if not CHROME:raise SystemExit("Set TERN_CHROME_HEADLESS to trusted local Chrome headless shell")
CHROME=str(pathlib.Path(CHROME).resolve(strict=True));checks=0
def check(ok,detail=None):
    global checks
    assert ok,detail
    checks+=1
with tempfile.TemporaryDirectory() as tmp:
    root=pathlib.Path(tmp);project,backend,dev,store,env=fixture(root/"app")
    origin=f"http://127.0.0.1:{dev}";before=snapshot(project);cache=root/"cache";cache.mkdir()
    print("Browser:",subprocess.check_output([CHROME,"--version"],text=True).strip(),"Playwright",importlib.metadata.version("playwright"),flush=True)
    note="Hybrid actual browser 🌊 <img src=x onerror=alert(1)> O'Reilly"
    for mode in ["write","read"]:
        with running([CLI,"dev",project,"--port",str(dev)],env,root/f"{mode}.log",origin):
            with sync_playwright() as p:
                browser=p.chromium.launch(executable_path=CHROME,headless=True,chromium_sandbox=True,args=["--disable-background-networking","--disable-component-update","--disable-sync"],env={**BASE,"XDG_CACHE_HOME":str(cache)})
                try:
                    page=browser.new_page(viewport={"width":1000,"height":790})
                    errors=[];page.on("pageerror",lambda e:errors.append(str(e)))
                    res=page.goto(origin+"/",wait_until="load",timeout=15000)
                    check(res.status==200 and "'wasm-unsafe-eval'" in res.headers["content-security-policy"])
                    page.locator("#status").filter(has_text="Ready").wait_for(state="visible",timeout=8000)
                    if mode=="write":
                        page.locator("#entry").fill(note);page.locator("#save").click()
                    else:page.locator("#load").click()
                    page.locator("#status").filter(has_text="Note synchronized").wait_for(state="visible",timeout=8000)
                    check(page.locator("#output").inner_text()==note and page.locator("#output img").count()==0)
                    with page.expect_navigation(wait_until="load",timeout=10000) as nav:
                        page.locator("#read-page").click()
                    resp=nav.value
                    check(page.url.endswith("/page/42") and resp.status==200 and resp.headers["content-type"]=="text/html; charset=utf-8")
                    csp=resp.headers["content-security-policy"]
                    check("default-src 'none'" in csp and "sha256-" in csp and "wasm-unsafe-eval" not in csp and "frame-ancestors 'none'" in csp)
                    check(page.title()=="Saved note #42" and page.locator("h1").inner_text()=="Saved note #42")
                    check(note in page.locator("main").inner_text() and page.locator("img,script").count()==0)
                    check(page.request.get(origin+"/server.tern").status==404)
                    check(page.request.get(origin+"/store/notes.terndb").status==404)
                    check(page.request.get(origin+"/dev_media.mjs").status==404)
                    page.go_back(wait_until="load",timeout=10000)
                    page.locator("#status").filter(has_text="Ready").wait_for(state="visible",timeout=10000)
                    page.locator("#load").click()
                    page.locator("#status").filter(has_text="Note synchronized").wait_for(state="visible",timeout=8000)
                    check(page.locator("#output").inner_text()==note and page.url==origin+"/")
                    check(not errors,errors)
                    print("Hybrid real Chrome",mode,"Wasm -> native SSR -> browser Back and persisted note PASS",flush=True)
                finally:browser.close()
        check(snapshot(project)==before)
    check(any(store.iterdir()))
print(f"PASS {checks} actual mixed Wasm/SSR browser assertions")
