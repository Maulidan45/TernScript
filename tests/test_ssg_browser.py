#!/usr/bin/env python3
"""Actual browser static HTML navigation, escaped content, no application JS."""
import http.server,importlib.metadata,os,pathlib,subprocess,tempfile,threading
from playwright.sync_api import sync_playwright
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
CHROME=os.environ.get("TERN_CHROME_HEADLESS")
if not CHROME:raise SystemExit("Set TERN_CHROME_HEADLESS to trusted local Chrome headless shell")
CHROME=str(pathlib.Path(CHROME).resolve(strict=True))
checks=0
def check(ok,detail=None):
    global checks
    assert ok,detail
    checks+=1
class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self,*args):pass
with tempfile.TemporaryDirectory() as tmp:
    root=pathlib.Path(tmp);site=root/"site";cache=root/"cache";cache.mkdir()
    subprocess.run([CLI,"ssg",ROOT/"examples/static_site/main.tern","-o",site],check=True)
    srv=http.server.ThreadingHTTPServer(("127.0.0.1",0),lambda *a,**k:Quiet(*a,directory=str(site),**k))
    thread=threading.Thread(target=srv.serve_forever,daemon=True);thread.start()
    origin=f"http://127.0.0.1:{srv.server_port}"
    print("Browser:",subprocess.check_output([CHROME,"--version"],text=True).strip(),"Playwright",importlib.metadata.version("playwright"),flush=True)
    try:
        # Validate content/navigation with JavaScript disabled; no app is running.
        with sync_playwright() as p:
            browser=p.chromium.launch(executable_path=CHROME,headless=True,chromium_sandbox=True,args=["--disable-background-networking","--disable-component-update","--disable-sync"],env={**os.environ,"XDG_CACHE_HOME":str(cache)})
            try:
                page=browser.new_page(java_script_enabled=False,viewport={"width":900,"height":700})
                resp=page.goto(origin+"/index.html",wait_until="load",timeout=10000)
                check(resp.status==200)
                check(page.title()=="Home" and page.locator("h1").inner_text()=="Build native, render static 🌊")
                check("<img src=x onerror=alert(1)> & O'Reilly" in page.locator("main").inner_text())
                check(page.locator("img,script").count()==0)
                check(page.locator("nav a[aria-current=page]").inner_text()=="Home")
                check(page.locator('meta[http-equiv="Content-Security-Policy"]').get_attribute("content").startswith("default-src 'none'"))
                check(page.request.get(origin+"/style.css").status==200)
                page.get_by_role("link",name="About",exact=True).click()
                check(page.url.endswith("/about.html") and page.title()=="About")
                check("No JavaScript is needed." in page.locator("main").inner_text())
                check(page.locator("nav a[aria-current=page]").inner_text()=="About")
                page.get_by_role("link",name="Home",exact=True).click()
                check(page.url.endswith("/index.html") and page.locator("h1").inner_text()=="Build native, render static 🌊")
                page.set_viewport_size({"width":375,"height":812})
                box=page.locator(".content").bounding_box()
                check(box is not None and box["x"]>=0 and box["x"]+box["width"]<=375)
                check(page.request.get(origin+"/main.tern").status==404)
                check(page.request.get(origin+"/app.wasm").status==404)
            finally:browser.close()
    finally:srv.shutdown();srv.server_close();thread.join(timeout=3)
print(f"PASS {checks} actual Chrome no-JavaScript static-site navigation/escaped-content assertions")
