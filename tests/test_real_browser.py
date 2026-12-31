#!/usr/bin/env python3
"""Optional actual headless Chrome test. No sandbox disabling, no public network.
TERN_CHROME_HEADLESS must point to a trusted local Chrome for Testing shell.
"""
import http.server
import json
import os
import pathlib
import shutil
import socket
import subprocess
import tempfile
import threading
import time
from playwright.sync_api import sync_playwright

ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
CHROME=os.environ.get("TERN_CHROME_HEADLESS")
if not CHROME:
    raise SystemExit("Set TERN_CHROME_HEADLESS to a local Chrome for Testing headless shell")
CHROME=str(pathlib.Path(CHROME).resolve(strict=True))
base={k:v for k,v in os.environ.items() if not k.startswith("TERN_")}
checks=0
def check(ok,detail=None):
    global checks
    assert ok,detail
    checks+=1

def port():
    with socket.socket() as s:
        s.bind(("127.0.0.1",0))
        return s.getsockname()[1]

def browser(url,root):
    cache=root/"cache";cache.mkdir(exist_ok=True)
    env={**base,"XDG_CACHE_HOME":str(cache)}
    # Dedicated headless process, with Chromium sandbox explicitly enabled.
    # No --no-sandbox, no --disable-web-security, no shared profile.
    with sync_playwright() as p:
        browser=p.chromium.launch(executable_path=CHROME,headless=True,chromium_sandbox=True,
              args=["--disable-background-networking","--disable-component-update","--disable-sync"],env=env)
        try:
            context=browser.new_context()
            page=context.new_page()
            errors=[]
            page.on("pageerror",lambda error:errors.append(str(error)))
            page.goto(url,wait_until="load",timeout=15000)
            page.locator('body[data-test-result="pass"], body[data-test-result="fail"]').wait_for(state="attached",timeout=15000)
            result=page.locator("body").get_attribute("data-test-result")
            check(result=="pass" and not errors,(result,errors,page.content()[-3000:]))
            return page.content()
        finally:
            browser.close()

class QuietHandler(http.server.SimpleHTTPRequestHandler):
    def log_message(self,*args):pass

with tempfile.TemporaryDirectory() as tmp:
    root=pathlib.Path(tmp)
    version=subprocess.run([CHROME,"--version"],capture_output=True,text=True,check=True).stdout.strip()
    print("Actual local browser:",version,flush=True)
    static=root/"static";static.mkdir()
    shutil.copy(ROOT/"targets/wasm/tern-host.mjs",static/"tern-host.mjs")
    subprocess.run([CLI,"build",ROOT/"examples/json_ui/main.tern","--target","wasm","--profile","size","-o",static/"app.wasm"],check=True)
    # Actual HTML DOM, click dispatch and render path. CSP/no-inline issue is
    # independently covered by the dev proxy below, use an external harness here.
    (static/"index.html").write_text('<!doctype html><html><head><meta charset="UTF-8"></head><body><main id="root"></main><script type="module" src="test.mjs"></script></body></html>')
    (static/"test.mjs").write_text('''
import {instantiateTern} from "./tern-host.mjs";
const errors=[];
const assert=(x,m)=>{if(!x)throw new Error(m)};
try{
 const app=await instantiateTern(await (await fetch("./app.wasm")).arrayBuffer(),()=>{},document.getElementById("root"),e=>errors.push(e));
 app.run();
 const input=document.getElementById("entry"),button=document.getElementById("inspect"),out=document.getElementById("output");
 assert(out.textContent==='"Halo 🌊"',"initial Wasm value");
 const attack='<img src=x onerror=alert(1)>🌊';
 input.value=JSON.stringify({name:attack});button.click();
 assert(out.textContent===JSON.stringify(attack)&&out.querySelector("img")===null,"literal HTML text");
 input.value='{"name":"first","name":"second"}';button.click();
 assert(out.textContent==="JSON tidak valid","duplicate JSON");
 for(let i=0;i<1500;i++){input.value=JSON.stringify({name:"value"+i+"🌊"});button.click();assert(out.textContent===JSON.stringify("value"+i+"🌊"),"callback "+i)}
 assert(errors.length===0,"no callback errors");
 input.value='{"name":42}';button.click();
 assert(errors.length===1&&String(errors[0]).includes("TERN-R0505"),"typed fault");
 assert(document.getElementById("root").childElementCount===0,"disposed DOM");
 document.body.dataset.testResult="pass";
}catch(e){document.body.dataset.testResult="fail";document.body.append(String(e))}
''')
    server=http.server.ThreadingHTTPServer(("127.0.0.1",0),lambda *a,**k:QuietHandler(*a,directory=str(static),**k))
    thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start()
    try:
        origin=f"http://127.0.0.1:{server.server_port}"
        browser(origin+"/index.html",root)
        print("Real Chrome JSON UI: 1500 callbacks, duplicate JSON, literal HTML, type fault/DOM disposal PASS.",flush=True)
    finally:
        server.shutdown();server.server_close();thread.join(timeout=3)
    # Dedicated copy of native+Wasm notes fixture, real unified strict loopback
    # dev proxy with CSP, real browser fetch/Origin and durable DB on restart.
    project=root/"notes";shutil.copytree(ROOT/"examples/persistent_notes",project)
    backend=port();devport=port()
    while devport==backend:devport=port()
    (project/"server.tern").write_text((project/"server.tern").read_text().replace("8097",str(backend)))
    (project/"ternscript.toml").write_text((project/"ternscript.toml").read_text().replace("8097",str(backend)))
    r=subprocess.run([CLI,"contracts",project/"server.tern"],capture_output=True,check=True)
    (project/"ui/contracts.json").write_bytes(r.stdout)
    store=root/"store";store.mkdir(mode=0o700)
    original=(project/"ui/app.mjs").read_text()
    note="Real browser: Unicode 🌊 <b>literal</b> O'Reilly"
    harness='''
const note=NOTE;const mode=MODE;
const assert=(x,m)=>{if(!x)throw new Error(m)};
try{
 const input=document.getElementById("entry"),save=document.getElementById("save"),load=document.getElementById("load"),out=document.getElementById("output"),status=document.getElementById("status");
 if(mode==="write"){input.value=note;save.click()}else load.click();
 const until=Date.now()+7000;
 while(save.disabled&&Date.now()<until)await new Promise(r=>setTimeout(r,20));
 assert(!save.disabled&&status.textContent==="Note synchronized",status.textContent);
 assert(out.textContent===note&&out.querySelector("b")===null,"durable literal note");
 let evalDenied=false;try{globalThis.eval("1+1")}catch(e){evalDenied=e instanceof EvalError}
 assert(evalDenied,"CSP must deny ordinary JavaScript eval");
 const sourceResponse=await fetch("/server.tern");
 assert(sourceResponse.status===404,"source file must not be served");
 document.body.dataset.testResult="pass";
}catch(e){document.body.dataset.testResult="fail";document.body.append(String(e))}
'''
    grant={**base,"TERN_ALLOW_LISTEN":f"127.0.0.1:{backend}","TERN_ALLOW_DB_STORE":"notes","TERN_DB_STORE_DIR":str(store)}
    for mode in ["write","read"]:
        (project/"ui/app.mjs").write_text(original+"\n"+harness.replace("NOTE",json.dumps(note,ensure_ascii=False)).replace("MODE",json.dumps(mode)))
        log=root/(mode+".log")
        with log.open("w+") as output:
            proc=subprocess.Popen([CLI,"dev",project,"--port",str(devport)],stdin=subprocess.DEVNULL,stdout=output,stderr=output,env=grant)
            try:
                deadline=time.monotonic()+15
                while time.monotonic()<deadline:
                    if proc.poll() is not None:break
                    if f"http://127.0.0.1:{devport}" in log.read_text():break
                    time.sleep(.05)
                check(proc.poll() is None and f"http://127.0.0.1:{devport}" in log.read_text(),log.read_text())
                browser(f"http://127.0.0.1:{devport}/",root)
                print(f"Real Chrome persistent notes {mode}: CSP, same-origin browser fetch, native SQLite and literal Unicode DOM PASS.",flush=True)
            finally:
                if proc.poll() is None:proc.terminate()
                try:proc.wait(timeout=6)
                except subprocess.TimeoutExpired:proc.kill();proc.wait()
    check(any(store.iterdir()))
print(f"PASS {checks} actual headless browser assertions (not simulated DOM; Chrome only, no public deployment)")
