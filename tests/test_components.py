#!/usr/bin/env python3
"""Contextual TernUI compiler, real Wasm host and browser component tests."""
import http.server,importlib.metadata,os,pathlib,shutil,subprocess,tempfile,threading
from playwright.sync_api import sync_playwright
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
CHROME=pathlib.Path(os.environ["TERN_CHROME_HEADLESS"]).resolve(strict=True)
N=0
def check(v,why=None):
 global N
 assert v,why
 N+=1
def run(args,ok=True,timeout=40):
 r=subprocess.run(list(map(str,args)),text=True,capture_output=True,timeout=timeout)
 if ok:assert r.returncode==0,(args,r.stdout,r.stderr)
 return r
with tempfile.TemporaryDirectory(prefix="tern-component.") as d:
 p=pathlib.Path(d);src=p/"main.tern";manifest=p/"ternscript.toml"
 manifest.write_text("[permissions]\nui_dom=true\n")
 def test(code,wasm=True,allow=True,err="TERN-E"):
  src.write_text(code)
  r=run([CLI,"check",src,*(["--target","wasm"] if wasm else [])],False)
  check((r.returncode==0)==allow,(r.stdout,r.stderr))
  if not allow:check(err in r.stdout+r.stderr,r)
 base='use std.ui\nfn handler(id:Int) {print(id)}\nui.on_click_int("button",1,handler)'
 test(base)
 test('use std.ui\nfn handler(id) {print(id+1)}\nui.on_click_int("button",1,handler)')
 test('use std.ui\nui.remove("card")')
 for code in [
   base.replace('1,handler','true,handler'),
   base.replace('1,handler','1.5,handler'),
   base.replace('1,handler','"x",handler'),
   base.replace('id:Int','id:Bool'),
   base.replace('id:Int','id:Float'),
   base.replace('id:Int','id:String'),
   base.replace('fn handler(id:Int) {print(id)}','fn handler() {}'),
   base.replace('fn handler(id:Int) {print(id)}','fn handler(id:Int,other:Int) {}'),
   base.replace('fn handler(id:Int) {print(id)}','fn handler(id:Int)->Int=id'),
   base.replace('fn handler','async fn handler'),
   base.replace('1,handler','1,missing'),
   base.replace('1,handler','1,handler()'),
   base.replace('1,handler','handler'),
   base.replace('1,handler','1,handler,1'),
   'use std.ui\nui.remove(42)',
   'use std.ui\nui.remove("x","y")',
   'use std.ui\nui.remove()',
 ]:test(code,allow=False)
 test(base,wasm=False,allow=False)
 manifest.write_text("[permissions]\nui_dom=false\n");test(base,allow=False)
 manifest.write_text("[permissions]\nui_dom=true\n")
 # A bounded table of distinct handlers. The name callback has no raw pointer ABI.
 huge='use std.ui\n'+'\n'.join(f'fn h{i}(id:Int) {{print(id)}}' for i in range(257))+'\n'+'\n'.join(f'ui.on_click_int("button",{i},h{i})' for i in range(257))
 test(huge,allow=False,err="too many contextual UI event handlers")
 # Actual example copied to a private temporary directory, only static assets served.
 project=p/"site";shutil.copytree(ROOT/"examples/components",project,ignore=shutil.ignore_patterns("app.wasm","tern-host.mjs"))
 wasm=project/"app.wasm";run([CLI,"build",project/"main.tern","--target","wasm","--profile","size","-o",wasm])
 shutil.copy2(ROOT/"targets/wasm/tern-host.mjs",project/"tern-host.mjs")
 wasm_bytes=wasm.stat().st_size
 check(wasm_bytes<8192,wasm_bytes)
 # Separate process uses a real forged Wasm + deterministic simulated DOM.
 js=run(["node",ROOT/"tests/test_components_host.mjs",wasm],timeout=30)
 check("PASS" in js.stdout,js)
 print(js.stdout.strip(),flush=True)
 # Serve just four assets; never expose source file or local directory listing.
 class Server(http.server.BaseHTTPRequestHandler):
  def log_message(self,*args):pass
  def do_GET(self):
   files={"/":"index.html","/style.css":"style.css","/app.mjs":"app.mjs","/tern-host.mjs":"tern-host.mjs","/app.wasm":"app.wasm"}
   name=files.get(self.path)
   if not name:self.send_error(404);return
   data=(project/name).read_bytes()
   kinds={"html":"text/html; charset=utf-8","mjs":"application/javascript","css":"text/css","wasm":"application/wasm"}
   self.send_response(200);self.send_header("Content-Type",kinds[name.split(".")[-1]])
   self.send_header("Content-Security-Policy","default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; connect-src 'self'; frame-ancestors 'none'")
   self.send_header("Content-Length",str(len(data)));self.end_headers();self.wfile.write(data)
 httpd=http.server.ThreadingHTTPServer(("127.0.0.1",0),Server)
 thread=threading.Thread(target=httpd.serve_forever,daemon=True);thread.start()
 origin=f"http://127.0.0.1:{httpd.server_port}"
 cache=p/"cache";cache.mkdir()
 try:
  with sync_playwright() as pw:
   browser=pw.chromium.launch(executable_path=str(CHROME),headless=True,chromium_sandbox=True,args=["--disable-background-networking","--disable-component-update","--disable-sync"],env={**os.environ,"XDG_CACHE_HOME":str(cache)})
   try:
    page=browser.new_page(viewport={"width":1000,"height":790});errors=[];page.on("pageerror",lambda e:errors.append(str(e)))
    response=page.goto(origin+"/",wait_until="load",timeout=15000)
    check(response.status==200 and "'wasm-unsafe-eval'" in response.headers["content-security-policy"])
    page.locator("#status").filter(has_text="Ready").wait_for(state="visible",timeout=10000)
    def value(id):return page.locator("#"+id).inner_text()
    check(value("left_value")=="0" and value("right_value")=="10")
    check(value("left_label")=="Counter kiri" and value("right_label")=="Counter kanan")
    page.locator("#left_add").click();page.locator("#left_add").click()
    check(value("left_value")=="2" and value("right_value")=="10")
    page.locator("#right_add").click();check(value("left_value")=="2" and value("right_value")=="11")
    page.locator("#min").click();check(value("context")=="-9223372036854775808")
    page.locator("#max").click();check(value("context")=="9223372036854775807")
    # Actual DOM event target metadata cannot change copied context.
    page.evaluate('document.querySelector("#left_add").dataset.context="1"')
    page.locator("#left_add").click();check(value("left_value")=="3" and value("right_value")=="11")
    # A generated subtree with caller-owned child cannot be removed.
    page.evaluate('const n=document.createElement("span");n.id="foreign";n.textContent="preserve";document.querySelector("#left_card").append(n)')
    page.locator("#remove_left").click()
    check(page.locator("#left_card").count()==1 and value("foreign")=="preserve" and "generated subtree" in value("error"))
    page.evaluate('document.querySelector("#foreign").remove();document.querySelector("#error").textContent=""')
    page.evaluate('window.oldButton=document.querySelector("#left_add")')
    page.locator("#remove_left").click();check(page.locator("#left_card").count()==0 and value("right_value")=="11")
    page.evaluate('window.oldButton.click()')
    page.locator("#mount_left").click();check(value("left_value")=="3")
    page.locator("#left_add").click();check(value("left_value")=="4")
    # No leaked generated node, listener or binding quotas over repeated reuse.
    page.evaluate('for(let i=0;i<300;i++){document.querySelector("#remove_left").click();document.querySelector("#mount_left").click()}')
    check(value("left_value")=="4" and page.locator("#left_card").count()==1)
    page.locator("#left_add").click();check(value("left_value")=="5" and value("right_value")=="11")
    # Reparent a generated listener outside authorized UI root; click ignored.
    page.evaluate('const b=document.querySelector("#right_add");document.body.append(b);b.click();document.querySelector("#right_card").append(b)')
    check(value("right_value")=="11")
    page.locator("#right_add").click();check(value("right_value")=="12")
    check(value("error")=="" and not errors,errors)
    check(page.request.get(origin+"/main.tern").status==404)
    page.locator("#dispose").click();check(value("status")=="Disposed" and page.locator("#root section").count()==0 and page.locator("#keep").count()==1)
    page.evaluate('window.oldButton.click()');check(page.locator("#keep").count()==1)
    print("Actual Chrome",subprocess.check_output([CHROME,"--version"],text=True).strip(),"Playwright",importlib.metadata.version("playwright"),"component UI passed",flush=True)
   finally:browser.close()
 finally:httpd.shutdown();httpd.server_close();thread.join()
print(f"PASS {N} contextual UI compiler, forged host, actual Chrome component/lifecycle checks; Wasm {wasm_bytes} bytes")
