#!/usr/bin/env python3
"""Optional actual Chrome Todo dashboard/CRUD browser regression under CSP."""
import importlib.metadata
import os
import pathlib
import tempfile
from playwright.sync_api import sync_playwright
from todo_fixture import ROOT,CLI,BASE,fixture,running
CHROME=os.environ.get("TERN_CHROME_HEADLESS")
if not CHROME:raise SystemExit("Set TERN_CHROME_HEADLESS to trusted local Chrome headless shell")
CHROME=str(pathlib.Path(CHROME).resolve(strict=True))
checks=0
def check(ok,detail=None):
    global checks
    assert ok,detail
    checks+=1

with tempfile.TemporaryDirectory() as tmp:
    root=pathlib.Path(tmp)
    project,backend,dev,store,env=fixture(root/"app")
    cache=root/"cache";cache.mkdir()
    from subprocess import check_output
    print("Browser:",check_output([CHROME,"--version"],text=True).strip(),"Playwright",importlib.metadata.version("playwright"),flush=True)
    for mode in ["write","read"]:
        with running([CLI,"dev",project,"--port",str(dev)],env,root/f"{mode}.log",f"http://127.0.0.1:{dev}"):
            with sync_playwright() as p:
                browser=p.chromium.launch(executable_path=CHROME,headless=True,chromium_sandbox=True,args=["--disable-background-networking","--disable-component-update","--disable-sync"],env={**BASE,"XDG_CACHE_HOME":str(cache)})
                try:
                    page=browser.new_page(viewport={"width":1100,"height":940})
                    errors=[];page.on("pageerror",lambda e:errors.append(str(e)))
                    response=page.goto(f"http://127.0.0.1:{dev}/",wait_until="load",timeout=15000)
                    check(response.status==200)
                    check("'wasm-unsafe-eval'" in response.headers["content-security-policy"] and "'unsafe-eval'" not in response.headers["content-security-policy"])
                    def text(id):return page.locator("#"+id).inner_text()
                    def ready():
                        page.locator('#status').filter(has_text="Ready").wait_for(state="visible",timeout=8000)
                        check(page.locator("#save").is_enabled() and page.locator("#cancel").is_disabled())
                    def click(id):
                        page.locator("#"+id).click();ready()
                    def fill(value):page.locator("#title_input").fill(value)
                    ready()
                    title="Browser 🌊 <img src=x> O'Reilly"
                    updated="Updated 🌊 <b>literal</b>"
                    if mode=="write":
                        check(text("total")=="0" and text("completed")=="0")
                        click("slot3");check(text("selected_id")=="3")
                        fill("");page.locator("#save").click();check("512" in text("result") and text("total")=="0")
                        fill("🌊"*129);page.locator("#save").click();check("512" in text("result") and text("total")=="0")
                        fill(title);click("save");check(text("loaded_title")==title and page.locator("#loaded_title img").count()==0)
                        check(text("total")=="1" and text("pending")=="1" and text("state3")=="Pending")
                        click("complete");check(text("state3")=="Complete" and text("completed")=="1")
                        fill(updated);click("save");check(text("state3")=="Complete" and text("loaded_title")==updated)
                        click("reopen");check(text("state3")=="Pending" and text("pending")=="1")
                        click("load");check(text("loaded_title")==updated and page.locator("#loaded_title b").count()==0)
                        click("slot6");fill("Another task");click("save");click("complete")
                        check(text("total")=="2" and text("pending")=="1" and text("completed")=="1")
                        # Optional actual screenshot of populated dashboard, before deletion.
                        if os.environ.get("TERN_TODO_SCREENSHOT"):
                            page.screenshot(path=os.environ["TERN_TODO_SCREENSHOT"],full_page=True)
                        click("delete");check(text("state6")=="Empty" and text("total")=="1")
                        click("slot3");click("load");click("complete")
                        check(text("state3")=="Complete" and text("loaded_title")==updated)
                    else:
                        check(text("total")=="1" and text("pending")=="0" and text("completed")=="1" and text("state3")=="Complete" and text("state6")=="Empty")
                        click("slot3");click("load");check(text("loaded_title")==updated and page.locator("#loaded_title b").count()==0)
                    # Real responsive layout at a phone-sized viewport,
                    # not a claim of certification on physical mobile browsers.
                    page.set_viewport_size({"width":375,"height":812})
                    r1=page.locator("#row1").bounding_box();r2=page.locator("#row2").bounding_box();r3=page.locator("#row3").bounding_box()
                    check(r1 is not None and r2 is not None and r3 is not None and abs(r1["y"]-r2["y"])<2 and r3["y"]>r1["y"])
                    grid=page.locator("#slot_grid").bounding_box()
                    check(grid is not None and grid["x"]>=0 and grid["x"]+grid["width"]<=375)
                    source=page.request.get(f"http://127.0.0.1:{dev}/server.tern")
                    check(source.status==404)
                    check(not errors,errors)
                    print("Actual Chrome Todo",mode,"CRUD/dashboard and durable literal Unicode PASS",flush=True)
                finally:browser.close()
    check(any(store.iterdir()))
print(f"PASS {checks} actual Chrome Todo assertions; sandbox, local only, no browser mock")
