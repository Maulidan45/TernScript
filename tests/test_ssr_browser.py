#!/usr/bin/env python3
"""Actual Chrome, native dynamic SSR route, no application JS."""
import importlib.metadata,os,pathlib,socket,subprocess,tempfile
from playwright.sync_api import sync_playwright
from todo_fixture import CLI,BASE,ROOT,running
CHROME=os.environ.get("TERN_CHROME_HEADLESS")
if not CHROME:raise SystemExit("Set TERN_CHROME_HEADLESS to trusted local Chrome headless shell")
CHROME=str(pathlib.Path(CHROME).resolve(strict=True))
checks=0
def check(ok,detail=None):
    global checks
    assert ok,detail
    checks+=1
with tempfile.TemporaryDirectory() as d:
    root=pathlib.Path(d);src=root/"main.tern";exe=root/"server";cache=root/"cache";cache.mkdir()
    with socket.socket() as s:s.bind(("127.0.0.1",0));port=s.getsockname()[1]
    src.write_text((ROOT/"examples/server_rendered/main.tern").read_text().replace("8113",str(port)))
    (root/"ternscript.toml").write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{port}"]\n')
    subprocess.run([CLI,"build",src,"-o",exe],check=True)
    origin=f"http://127.0.0.1:{port}"
    print("Browser:",subprocess.check_output([CHROME,"--version"],text=True).strip(),"Playwright",importlib.metadata.version("playwright"),flush=True)
    with running([exe],{**BASE,"TERN_ALLOW_LISTEN":f"127.0.0.1:{port}","TERN_HTTP_WORKERS":"4","TERN_HTTP_GRACEFUL":"1"},root/"run.log","listening"):
        with sync_playwright() as p:
            browser=p.chromium.launch(executable_path=CHROME,headless=True,chromium_sandbox=True,args=["--disable-background-networking","--disable-component-update","--disable-sync"],env={**BASE,"XDG_CACHE_HOME":str(cache)})
            try:
                page=browser.new_page(java_script_enabled=False,viewport={"width":980,"height":740})
                for id,title in [(1,"Native SSR — Home"),(2,"Native SSR — About")]:
                    response=page.goto(f"{origin}/page/{id}",wait_until="load",timeout=10000)
                    check(response.status==200 and response.headers["content-type"].startswith("text/html"))
                    check("default-src 'none'" in response.headers["content-security-policy"] and "sha256-" in response.headers["content-security-policy"])
                    check(page.title()==title and page.locator("h1").inner_text()==title)
                    check("<img src=x onerror=alert(1)> & O'Reilly 🌊" in page.locator("main").inner_text())
                    check(f"Request ID: {id}" in page.locator("main").inner_text())
                    check(page.locator("img,script").count()==0)
                    check(page.locator("style").count()==1)
                    page.set_viewport_size({"width":375,"height":812})
                    box=page.locator(".content").bounding_box()
                    check(box is not None and box["x"]>=15 and box["x"]+box["width"]<=360)
                check(page.request.get(origin+"/main.tern").status==404)
                check(page.request.get(origin+"/metric/42").json()==42)
            finally:browser.close()
print(f"PASS {checks} actual Chrome dynamic native SSR assertions with JavaScript disabled")
