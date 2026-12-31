#!/usr/bin/env python3
"""Actual sandboxed Chrome + generated Wasm + official compiled Tailwind CSS."""
import contextlib,gzip,hashlib,http.server,json,os,pathlib,shutil,subprocess,tempfile,threading,zipfile
from playwright.sync_api import sync_playwright
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
EXAMPLE=ROOT/"examples/tailwind_counter"
CHROME=pathlib.Path(os.environ["TERN_CHROME_HEADLESS"]).resolve(strict=True)
TWC=pathlib.Path(os.environ["TERN_TAILWIND_CLI"]).resolve(strict=True)
TWDIGEST="e47695cee3f0d90623a91f3939b08bdee610eb5ad99340adff9d4145b284d6cc"
CSP="default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'"
checks=0
def check(ok,detail=""):
    global checks
    assert ok,detail
    checks+=1
def run(args,cwd=None):
    return subprocess.run(list(map(str,args)),cwd=cwd,check=True,capture_output=True,text=True,timeout=30)
check(hashlib.sha256(TWC.read_bytes()).hexdigest()==TWDIGEST,"unexpected Tailwind binary")
with tempfile.TemporaryDirectory(prefix="tern-tailwind.") as d:
    p=pathlib.Path(d)
    for name in ("main.tern","ternscript.toml","index.html","app.mjs","input.css"):
        shutil.copy2(EXAMPLE/name,p/name)
    shutil.copy2(ROOT/"targets/wasm/tern-host.mjs",p/"tern-host.mjs")
    run([TWC,"-i","input.css","-o","style.css","--minify"],cwd=p)
    css=(p/"style.css").read_bytes()
    check(css==(EXAMPLE/"style.css").read_bytes(),"Tailwind output is not reproducible")
    check(b"tailwindcss v4.3.5" in css)
    check(b"hover\\:bg-blue-500" in css and b"sm\\:p-8" in css and b"text-emerald-300" in css)
    run([CLI,"build",p/"main.tern","--target","wasm","--profile","size","-o",p/"app.wasm"])
    assets={"index.html":"text/html; charset=utf-8","app.mjs":"text/javascript","tern-host.mjs":"text/javascript","style.css":"text/css; charset=utf-8","app.wasm":"application/wasm"}
    files={k:(p/k).read_bytes() for k in assets}
    # Optional deploy-only ZIP verification: serve the real packaged asset bytes.
    demo=os.environ.get("TERN_TAILWIND_DEMO_ZIP")
    if demo:
        with zipfile.ZipFile(demo) as z:
            check(z.testzip() is None)
            names=set(z.namelist());check(names==set(assets)|{"TAILWIND-LICENSE.txt","LICENSE-TERNSCRIPT.txt","README.txt","SHA256SUMS"},names)
            for line in z.read("SHA256SUMS").decode().splitlines():
                digest,name=line.split("  ",1)
                assert name in names
                check(hashlib.sha256(z.read(name)).hexdigest()==digest,name)
            packaged={k:z.read(k) for k in assets}
            check(packaged==files,"packaged assets differ from fresh compiler output")
            files=packaged
    served=[]
    class Handler(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            name="index.html" if self.path=="/" else self.path[1:]
            served.append(self.path)
            if name not in assets:
                self.send_error(404);return
            b=files[name]
            self.send_response(200);self.send_header("Content-Type",assets[name]);self.send_header("Content-Length",str(len(b)));self.send_header("Content-Security-Policy",CSP);self.send_header("Cache-Control","no-store");self.send_header("X-Content-Type-Options","nosniff");self.end_headers();self.wfile.write(b)
        def log_message(self,*args):pass
    with http.server.ThreadingHTTPServer(("127.0.0.1",0),Handler) as server:
        thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start()
        origin=f"http://127.0.0.1:{server.server_address[1]}"
        try:
            with sync_playwright() as pw:
                b=pw.chromium.launch(executable_path=str(CHROME),headless=True,chromium_sandbox=True,args=["--disable-background-networking","--disable-component-update","--disable-sync"])
                try:
                    page=b.new_page(viewport={"width":375,"height":810})
                    errors=[];requests=[]
                    page.on("pageerror",lambda e:errors.append(str(e)))
                    page.on("request",lambda req:requests.append(req.url))
                    res=page.goto(origin+"/",wait_until="load",timeout=15000)
                    check(res.status==200 and res.headers["content-security-policy"]==CSP)
                    page.locator("#increment").wait_for()
                    check(page.locator("#error").inner_text()=="",page.locator("#error").inner_text())
                    check(page.locator("#title").inner_text()=="TernScript + Tailwind")
                    check(page.locator("#value").inner_text()=="0")
                    styles=lambda id,prop:page.locator("#"+id).evaluate("(e,p)=>getComputedStyle(e)[p]",prop)
                    check(styles("card","paddingTop")=="16px",styles("card","paddingTop"))
                    check(styles("value","fontSize")=="36px",styles("value","fontSize"))
                    check(styles("increment","paddingLeft")=="16px")
                    check(styles("increment","borderRadius")=="8px")
                    check(styles("increment","fontWeight")=="600")
                    bg=styles("increment","backgroundColor")
                    check(bg not in ("rgba(0, 0, 0, 0)","transparent"))
                    check(styles("increment","color")=="rgb(255, 255, 255)",styles("increment","color"))
                    page.locator("#increment").hover()
                    page.wait_for_function("(before)=>getComputedStyle(document.querySelector('#increment')).backgroundColor!==before",arg=bg)
                    check(styles("increment","backgroundColor")!=bg)
                    page.set_viewport_size({"width":1000,"height":800})
                    page.wait_for_function("getComputedStyle(document.querySelector('#card')).paddingTop==='32px'")
                    check(styles("card","paddingTop")=="32px")
                    note_before=styles("note","color")
                    page.locator("#increment").click();page.locator("#increment").click()
                    check(page.locator("#value").inner_text()=="2")
                    check(page.locator("#note").inner_text()=="Nilai berhasil diperbarui")
                    check(page.locator("#note").get_attribute("class")=="text-sm text-emerald-300")
                    check(styles("note","color")!=note_before)
                    check(page.locator("#increment").get_attribute("type")=="button")
                    def perf():
                        return page.evaluate("""() => [...performance.getEntriesByType('navigation'),...performance.getEntriesByType('resource')].filter(e=>new URL(e.name).origin===location.origin).map(e=>({path:new URL(e.name).pathname,transfer:e.transferSize,body:e.encodedBodySize}))""")
                    cold=perf()
                    check(set(x["path"] for x in cold)=={"/","/style.css","/app.mjs","/tern-host.mjs","/app.wasm"},cold)
                    page.evaluate("window.dispatchEvent(new Event('pagehide'))")
                    check(page.locator("#root").locator("*").count()==0)
                    check(page.locator("#error").count()==1)
                    page.reload(wait_until="load");page.locator("#increment").wait_for()
                    check(page.locator("#value").inner_text()=="0")
                    warm=perf()
                    check(not errors,errors)
                    check(all(req.startswith(origin+"/") for req in requests),requests)
                    check(all(x in ["/","/style.css","/app.mjs","/tern-host.mjs","/app.wasm","/favicon.ico"] for x in served),served)
                    report={"checks":checks,"tailwind_version":"4.3.5","chrome":run([CHROME,"--version"]).stdout.strip(),"css_bytes":len(css),"css_gzip_bytes":len(gzip.compress(css,mtime=0)),"wasm_bytes":len(files["app.wasm"]),"all_assets_bytes":sum(map(len,files.values())),"all_assets_estimated_gzip_bytes":sum(len(gzip.compress(v,mtime=0)) for v in files.values()),"cold_transfer_bytes":sum(x["transfer"] for x in cold),"reload_transfer_bytes":sum(x["transfer"] for x in warm),"limits":"Actual loopback Chrome, no-store/no compression. gzip per-file estimate, not a production transfer claim. No CDN or Tailwind/Node runtime; static CSS plus standard Wasm host."}
                    print(json.dumps(report,indent=2))
                finally:b.close()
        finally:server.shutdown();thread.join(3)
