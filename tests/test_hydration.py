#!/usr/bin/env python3
"""Native escaped routed SSR and opt-in same-origin Wasm enhancement."""
import hashlib,base64,http.client,json,os,pathlib,re,shutil,socket,subprocess,tempfile
from playwright.sync_api import sync_playwright
from todo_fixture import running,port
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
CHROME=pathlib.Path(os.environ["TERN_CHROME_HEADLESS"]).resolve(strict=True)
BASE={k:v for k,v in os.environ.items() if not k.startswith("TERN_")}
N=0
def check(v,why=None):
 global N
 assert v,why
 N+=1
def run(args,ok=True,env=BASE,timeout=40):
 r=subprocess.run(list(map(str,args)),env=env,text=True,capture_output=True,timeout=timeout)
 if ok:assert r.returncode==0,(args,r.stdout,r.stderr)
 return r
def request(p,path,method="GET",body=None,headers=None):
 c=http.client.HTTPConnection("127.0.0.1",p,timeout=5)
 try:
  c.request(method,path,body,headers or ({"Content-Type":"application/json"} if body is not None else {}))
  r=c.getresponse();return r.status,r.read(),dict(r.getheaders())
 finally:c.close()
hash_csp=base64.b64encode(hashlib.sha256((ROOT/"runtime/json/src/page.css").read_bytes()).digest()).decode()
ssr=f"default-src 'none'; style-src 'sha256-{hash_csp}'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
hydrate=f"default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'sha256-{hash_csp}'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
def html(body,headers,counter,regular=False):
 check(headers["Content-Type"]=="text/html; charset=utf-8" and headers["Cache-Control"]=="no-store")
 check(headers["X-Content-Type-Options"]=="nosniff" and headers["Referrer-Policy"]=="no-referrer")
 check(headers["Content-Security-Policy"]==(ssr if regular else hydrate),headers)
 check(int(headers["Content-Length"])==len(body) and len(body)<=65536)
 s=body.decode()
 if regular:
  check("<script" not in s and "tern-root" not in s and "SSR statis" in s)
 else:
  check(s.count('<main id="tern-root">')==1 and s.count('<output id="tern-count">')==1)
  check(f'<output id="tern-count">{counter}</output>' in s and '<button id="tern-inc" type="button" disabled>' in s)
  check(s.count('<script type="module" src="/app.mjs"></script>')==1 and s.count("<script")==1)
  check("&lt;img src=x onerror=alert(1)&gt;" in s and "<img" not in s and "Server rendered" in s)
  check("http://" not in s and "https://" not in s and "'unsafe-inline'" not in headers["Content-Security-Policy"])
 check(hashlib.sha256(re.search(r"<style>(.*?)</style>",s,re.S).group(1).encode()).digest()==base64.b64decode(hash_csp))
with tempfile.TemporaryDirectory(prefix="tern-hydrate.") as d:
 p=pathlib.Path(d);backend=port();dev=port()
 while dev==backend:dev=port()
 src=p/"main.tern";manifest=p/"ternscript.toml";exe=p/"server"
 original=(ROOT/"examples/hydrated/server.tern").read_text().replace("8136",str(backend))
 perms=f'[permissions]\nnetwork_listen=["127.0.0.1:{backend}"]\nnetwork_hydrate=true\n'
 manifest.write_text(perms);src.write_text(original)
 def reject(code,grant=perms,substring="TERN-E"):
  src.write_text(code);manifest.write_text(grant)
  r=run([CLI,"check",src],False);check(r.returncode!=0 and substring in r.stdout+r.stderr,r)
 reject(original,perms.replace("network_hydrate=true",""),"network_hydrate")
 reject(original,perms.replace("network_hydrate=true","network_hydrate=false"),"network_hydrate")
 reject(original.replace("http.serve_routes(","http.serve_routes_auth("),perms+"network_bearer=true\n","static plaintext")
 reject(original.replace("http.serve_routes(","http.serve_routes_tls("),perms+"network_tls=true\n","static plaintext")
 reject(original.replace("http.serve_routes(","http.serve_routes_tls_auth("),perms+"network_bearer=true\nnetwork_tls=true\n","static plaintext")
 reject(original.replace(f"print(http.serve_routes({backend},",f"let p={backend}\nprint(http.serve_routes(p,"),substring="static plaintext")
 reject(original.replace('"/plain",static_page','"/counter",static_page'),substring="duplicate")
 reject(original.replace('fn page(id:Int)->Text','fn page(id:Int,other:Int)->Text'),substring="arity")
 reject(original.replace('fn page(id:Int)->Text','fn page(id:Int)->Int'))
 manifest.write_text(perms);src.write_text(original)
 contract=json.loads(run([CLI,"contracts",src]).stdout)
 check(contract["endpoints"][0]["hydration"]=="wasm" and contract["endpoints"][0]["contentType"]=="text/html")
 check("hydration" not in contract["endpoints"][1] and contract["endpoints"][1]["contentType"]=="text/html")
 ctx=json.loads(run([CLI,"context",src]).stdout);check(ctx["effects"]["network_hydrate"] is True)
 # Malformed document cases rejected before HTML rendering.
 valid={"title":"a","heading":"h","paragraphs":["secret-bad"],"counter":1}
 bad=[
  "not JSON",json.dumps({k:v for k,v in valid.items() if k!="counter"}),
  json.dumps({**valid,"counter":9223372036854775808}),json.dumps({**valid,"counter":-9223372036854775809}),
  json.dumps({**valid,"counter":1.0}),json.dumps({**valid,"counter":True}),json.dumps({**valid,"counter":"1"}),
  json.dumps({**valid,"counter":None}),json.dumps({**valid,"src":"https://example.invalid"}),
  '{"title":"a","heading":"h","paragraphs":["secret-bad"],"counter":1,"counter":2}',
  json.dumps({**valid,"title":"x"*129}),json.dumps({**valid,"paragraphs":["x"]*17}),
  json.dumps({**valid,"paragraphs":["&"*4096]*4}),json.dumps({**valid,"heading":"bad\x00control"}),
 ]
 branches="\n".join(f'    if id=={100+i} {{return text.new({json.dumps(raw,ensure_ascii=False)})}}' for i,raw in enumerate(bad))
 code=original.replace('fn page(id:Int)->Text {','fn page(id:Int)->Text {\n'+branches)
 cases=[("/counter/7","GET",None,200,7),("/counter/42","GET",None,200,42),("/counter/0","GET",None,200,-2**63),("/counter/9223372036854775807","GET",None,200,2**63-1),("/plain/1","GET",None,200,None)]
 cases += [(f"/counter/{100+i}","GET",None,500,None) for i in range(len(bad))]
 cases += [("/counter/01","GET",None,400,None),("/counter/-1","GET",None,400,None),("/counter/9223372036854775808","GET",None,400,None),("/counter/7?x=1","GET",None,400,None),("/counter/7","POST",b"{}",405,None),("/counter/a/1","GET",None,404,None),("/nope/1","GET",None,404,None),("/app.mjs","GET",None,404,None)]
 src.write_text(code.replace(",400,",f",{len(cases)},"))
 run([CLI,"build",src,"-o",exe]);env=BASE|{"TERN_ALLOW_LISTEN":f"127.0.0.1:{backend}"}
 denied=run([exe],env=env);check(denied.stdout=="77\n" and "listening" not in denied.stderr and "hydration permission" in denied.stderr,denied)
 denied=run([exe],env=env|{"TERN_ALLOW_HYDRATE":"yes"});check(denied.stdout=="77\n" and "listening" not in denied.stderr)
 for workers in ("1","4"):
  proc=subprocess.Popen([exe],env=env|{"TERN_ALLOW_HYDRATE":"loopback","TERN_HTTP_WORKERS":workers},stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
  try:
   check("listening" in proc.stderr.readline())
   for path,method,body,status,counter in cases:
    actual,data,h=request(backend,path,method,body)
    check(actual==status,(path,actual,data[:150]))
    if status==200:html(data,h,counter,regular=path.startswith("/plain"))
    if status==500:check(data==b"Internal Server Error" and "Content-Security-Policy" not in h and "secret-bad" not in data.decode())
    if status==405:check(h["Allow"]=="GET")
   out,err=proc.communicate(timeout=8);check(proc.returncode==0 and out=="0\n" and "secret-bad" not in err,(out,err))
  finally:
   if proc.poll() is None:proc.kill();proc.wait()
 # HTML endpoint remains forbidden for typed JSON compiler and browser bridge.
 ui=p/"client";ui.mkdir();(ui/"contracts.json").write_text(json.dumps(contract));(ui/"ternscript.toml").write_text('[permissions.api_contracts.read]\ncontract="contracts.json"\nendpoint=0\n');(ui/"main.tern").write_text('use std.api\nuse std.text\nfn done(status:Int,body:Text) {text.print(body)}\nassert(api.get_text("read",1,done)==0)')
 r=run([CLI,"check",ui/"main.tern","--target","wasm"],False);check(r.returncode!=0 and "HTML or non-JSON" in r.stderr,r)
 node=ui/"reject.mjs";node.write_text(f'''import {{createContractClient}} from {json.dumps((ROOT/"targets/web/contract-client.mjs").as_uri())};import fs from "node:fs";let called=false;const contract=JSON.parse(fs.readFileSync({json.dumps(str(ui/"contracts.json"))},"utf8"));const client=createContractClient(contract,"http://127.0.0.1:{backend}",()=>{{called=true;throw Error("unexpected fetch")}});try{{await client.call(0,1);process.exit(2)}}catch(e){{if(called||!String(e).includes("HTML or non-JSON"))process.exit(3)}}''')
 run(["node",node]);check(True)
 js=run(["node",ROOT/"tests/test_hydrate_media.mjs"]);check("PASS" in js.stdout);print(js.stdout.strip(),flush=True)
 # Exact contract and app assets from the compiler, actual native backend via local dev.
 project=p/"project";shutil.copytree(ROOT/"examples/hydrated",project)
 (project/"server.tern").write_text(original);(project/"ternscript.toml").write_text(perms)
 (project/"ui/contracts.json").write_text(json.dumps(contract))
 # dev verifies contract equality and explicit hydration grant before bind.
 r=run([CLI,"dev",project,"--port",str(dev)],False,env);check(r.returncode!=0 and "TERN_ALLOW_HYDRATE=loopback" in r.stderr,r)
 stale=json.loads((project/"ui/contracts.json").read_text());stale["endpoints"][0].pop("hydration")
 (project/"ui/contracts.json").write_text(json.dumps(stale))
 env=env|{"TERN_ALLOW_HYDRATE":"loopback","TERN_HTTP_WORKERS":"4"}
 r=run([CLI,"dev",project,"--port",str(dev)],False,env);check(r.returncode!=0 and "stale ui/contracts.json" in r.stderr,r)
 (project/"ui/contracts.json").write_text(json.dumps(contract))
 # Do not weaken legacy dev/no-grant or mixed JSON/HTML restrictions.
 frontend_manifest=project/"ui/ternscript.toml";frontend_manifest.write_text("[permissions]\nui_dom=false\n")
 r=run([CLI,"dev",project,"--port",str(dev)],False,env);check(r.returncode!=0 and "explicit frontend API grants" in r.stderr,r)
 frontend_manifest.write_text("[permissions]\nui_dom=true\n")
 nohydrate=original.replace("GET_HYDRATE","GET_PAGE")
 mixed=original.replace("print(http.serve_routes(", "fn metric(id:Int)->Int=id\nprint(http.serve_routes(").replace('"/plain",static_page))','"/plain",static_page,"GET","/metric",metric))')
 for invalid in (nohydrate,mixed):
  (project/"server.tern").write_text(invalid)
  (project/"ui/contracts.json").write_text(run([CLI,"contracts",project/"server.tern"]).stdout)
  r=run([CLI,"dev",project,"--port",str(dev)],False,env);check(r.returncode!=0 and "explicit frontend API grants" in r.stderr,r)
 (project/"server.tern").write_text(original);(project/"ui/contracts.json").write_text(json.dumps(contract))
 origin=f"http://127.0.0.1:{dev}"
 with running([CLI,"dev",project,"--port",str(dev)],env,p/"dev.log",origin):
  with sync_playwright() as pw:
   browser=pw.chromium.launch(executable_path=str(CHROME),headless=True,chromium_sandbox=True,args=["--disable-background-networking","--disable-component-update","--disable-sync"])
   try:
    nojs=browser.new_context(java_script_enabled=False);page=nojs.new_page()
    response=page.goto(origin+"/counter/7",wait_until="load",timeout=15000)
    check(response.status==200 and response.headers["content-security-policy"]==hydrate)
    check(page.locator("#tern-count").inner_text()=="7" and page.locator("#tern-inc").is_disabled() and page.locator("#tern-status").inner_text()=="Server rendered")
    check(page.locator("img").count()==0 and "<img src=x" in page.locator("main").inner_text())
    nojs.close()
    ctx=browser.new_context();page=ctx.new_page();errors=[];urls=[]
    page.on("pageerror",lambda e:errors.append(str(e)));page.on("request",lambda req:urls.append(req.url))
    page.goto(origin+"/",wait_until="load")
    page.get_by_role("link",name="Counter 7").click()
    page.locator("#tern-status").filter(has_text="Aktif").wait_for(timeout=10000)
    check(page.locator("#tern-root").count()==1 and page.locator("#tern-count").inner_text()=="7")
    page.locator("#tern-inc").click();check(page.locator("#tern-count").inner_text()=="8")
    # Inline script deliberately injected by fixture must be blocked by CSP.
    page.evaluate('const s=document.createElement("script");s.textContent="window.__injected=true";document.body.append(s)')
    check(page.evaluate("window.__injected===undefined"))
    # Explicit page transition events exercise teardown + BFCache remount.
    page.evaluate('window.dispatchEvent(new PageTransitionEvent("pagehide"))')
    check(page.locator("#tern-inc").is_disabled())
    page.evaluate('window.dispatchEvent(new PageTransitionEvent("pageshow",{persisted:true}))')
    page.locator("#tern-status").filter(has_text="Aktif").wait_for(timeout=10000)
    page.locator("#tern-inc").click();check(page.locator("#tern-count").inner_text()=="9" and page.locator("#tern-root").count()==1)
    page.go_back(wait_until="load");check(page.url==origin+"/")
    page.get_by_role("link",name="Counter 42").click()
    page.locator("#tern-status").filter(has_text="Aktif").wait_for(timeout=10000)
    check(page.locator("#tern-count").inner_text()=="42")
    page.locator("#tern-inc").click();check(page.locator("#tern-count").inner_text()=="43")
    page.goto(origin+"/counter/0");page.locator("#tern-status").filter(has_text="Aktif").wait_for(timeout=10000)
    check(page.locator("#tern-count").inner_text()=="-9223372036854775808")
    page.locator("#tern-inc").click();check(page.locator("#tern-count").inner_text()=="-9223372036854775807")
    page.goto(origin+"/counter/9223372036854775807");page.locator("#tern-status").filter(has_text="Aktif").wait_for(timeout=10000)
    check(page.locator("#tern-count").inner_text()=="9223372036854775807")
    page.locator("#tern-inc").click();check("maksimum" in page.locator("#tern-status").inner_text() and page.locator("#tern-count").inner_text()=="9223372036854775807")
    response=page.goto(origin+"/plain/1");check(response.status==200 and response.headers["content-security-policy"]==ssr and page.locator("script").count()==0)
    check(page.request.get(origin+"/main.tern").status==404 and page.request.get(origin+"/app.wasm").status==200)
    check(page.request.get(origin+"/counter/7",headers={"Sec-Fetch-Site":"cross-site"}).status==403)
    check(all(x.startswith(origin+"/") for x in urls),urls);check(not errors,errors)
    ctx.close()
   finally:browser.close()
print(f"PASS {N} native routed hydration, permission, strict renderer, CSP and actual Chrome checks")
