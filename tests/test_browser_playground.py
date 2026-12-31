#!/usr/bin/env python3
"""Exercise actual sandboxed Chrome, local file and worker; not mobile-device certification."""
import hashlib,importlib.metadata,os,pathlib,subprocess,tempfile
from playwright.sync_api import sync_playwright, expect as pw_expect
root=pathlib.Path(__file__).resolve().parents[1]
engine=os.environ.get("TERN_BROWSER_ENGINE","chromium")
assert engine in ("chromium","webkit")
chrome=pathlib.Path(os.environ["TERN_CHROME_HEADLESS"]).resolve(strict=True) if engine=="chromium" else None
page_file=pathlib.Path(os.environ.get("TERN_PLAYGROUND_HTML",root/"dist/ternscript-playground.html")).resolve()
wasm=root/"target/wasm32-unknown-unknown/release/tern_browser.wasm"
assert page_file.is_file() and wasm.is_file()
checks=0
def expect(value,detail):
 global checks
 assert value,detail
 checks+=1
def leb(data,pos):
 value=0;shift=0
 while True:
  b=data[pos];pos+=1;value|=(b&127)<<shift
  if b&128==0:return value,pos
  shift+=7
  assert shift<=35
data=wasm.read_bytes();assert data[:8]==b"\x00asm\x01\x00\x00\x00"
pos=8
while pos<len(data):
 sec=data[pos];pos+=1;n,p=leb(data,pos)
 if sec==5:
  count,i=leb(data,p);flags,i=leb(data,i);minimum,i=leb(data,i);maximum,i=leb(data,i)
  expect(count==1 and flags==1 and maximum==512,("memory",count,flags,minimum,maximum))
  break
 pos=p+n
else:raise AssertionError("missing bounded memory")
print("Wasm bounded maximum",maximum*65536,"bytes, SHA",hashlib.sha256(data).hexdigest())
with tempfile.TemporaryDirectory() as d,sync_playwright() as pw:
 browser=pw.chromium.launch(executable_path=str(chrome),headless=True,chromium_sandbox=True,args=["--disable-background-networking","--disable-component-update","--disable-sync"],env={**os.environ,"XDG_CACHE_HOME":d}) if engine=="chromium" else pw.webkit.launch(headless=True,env={**os.environ,"XDG_CACHE_HOME":d})
 browser_version=browser.version
 try:
  for view in ("desktop","mobile-viewport"):
   args={"viewport":{"width":1100,"height":820}} if view=="desktop" else {"viewport":{"width":390,"height":844},"is_mobile":True,"has_touch":True,"device_scale_factor":2}
   ctx=browser.new_context(**args,accept_downloads=True)
   page=ctx.new_page()
   errors=[];requests=[]
   page.on("pageerror",lambda e:errors.append(str(e)))
   page.on("request",lambda r:requests.append(r.url) if r.url.startswith(("http:","https:")) else None)
   page.goto(page_file.as_uri(),wait_until="load",timeout=15000)
   expect(page.title().startswith("TernScript"),view)
   expect(page.evaluate("document.documentElement.scrollWidth<=window.innerWidth"),"viewport overflow")
   expect(page.evaluate("document.querySelector('#run').getBoundingClientRect().height>=44"),"touch target")
   def invoke(source,mode="run",expected=None,contains=None,ok=True):
    page.locator("#code").fill(source)
    page.locator("#"+mode).click()
    pw_expect(page.locator("#run")).to_be_enabled(timeout=10000)
    result=page.locator("#output").inner_text()
    state=page.locator("#status").get_attribute("data-kind")
    expect((state=="ok")==ok,(view,source,state,result))
    if expected is not None:expect(result.rstrip("\n")==expected,(view,result,expected))
    if contains is not None:expect(contains in result,(view,result,contains))
   invoke('print("Hello, TernScript!")',expected="Hello, TernScript!")
   page.select_option("#example","calculator")
   src=page.locator("#code").input_value()
   invoke(src,expected="Answer: 30\n120")
   invoke('var n=0\nwhile n<4 {print(n)\nn+=1}',expected="0\n1\n2\n3")
   invoke('fn main() {print("main")}',expected="main")
   invoke('fn f(n:Int)->Int {if n==0 {return 1}\nreturn n*f(n-1)}\nprint(f(6))',expected="720")
   invoke('print("<img src=x onerror=alert(1)> Dana 🌊")',expected="<img src=x onerror=alert(1)> Dana 🌊")
   expect(page.locator("#output img").count()==0,"output not interpreted as HTML")
   invoke('let n=9223372036854775807\nprint(n+1)',contains="overflow",ok=False)
   invoke('assert(false)',contains="assertion failed",ok=False)
   invoke('while true {}',contains="work limit",ok=False)
   invoke('while true {}',mode="check",expected="Check passed")
   invoke('fn f(n:Int)->Int {return f(n+1)}\nprint(f(0))',contains="call-depth limit",ok=False)
   invoke('use std.http\nprint(1)',contains="no module/import resolver",ok=False)
   invoke('let x=[1,2]\nprint(x[0])',contains="outside the offline scalar preview",ok=False)
   invoke('print(unknown_name)',mode="check",contains="TERN-E",ok=False)
   invoke('print("x")\n'+" "*16384,contains="16 KiB",ok=False)
   invoke('for i in 0..1000 {print("12345678901234567890")}',contains="output limit",ok=False)
   source='print("export proof")\n'
   page.locator("#code").fill(source)
   with page.expect_download(timeout=10000) as dd:page.locator("#export").click()
   download=dd.value
   expect(download.suggested_filename=="main.tern","source export name")
   expect(pathlib.Path(download.path()).read_text()==source,"source export bytes")
   page.locator("#example").select_option("hello")
   expect("Ready." in page.locator("#output").inner_text(),"example clears stale output")
   invoke(page.locator("#code").input_value(),expected="Hello, TernScript!")
   page.screenshot(path=str(pathlib.Path(os.environ.get("TERN_PLAYGROUND_SCREENSHOT_DIR",root/"target"))/("playground-"+view+("-webkit" if engine=="webkit" else "")+".png")))
   expect(not requests,("network",requests));expect(not errors,("page errors",errors))
   ctx.close()
 finally:browser.close()
print("PASS",checks,engine,"offline Worker, input, limits, source export, desktop/mobile viewport checks.")
print("Browser",subprocess.check_output([str(chrome),"--version"],text=True).strip() if chrome else "WebKit Linux "+browser_version,"Playwright",importlib.metadata.version("playwright"))
