#!/usr/bin/env python3
"""Actual hybrid local server, SSR response media and Wasm/API/durability."""
import base64,hashlib,http.client,json,os,pathlib,re,socket,subprocess,tempfile,time
from hybrid_fixture import ROOT,CLI,BASE,fixture,running,refresh,snapshot
checks=0
def check(ok,detail=None):
    global checks
    assert ok,detail
    checks+=1
def req(port,path,method="GET",headers=None,body=None):
    c=http.client.HTTPConnection("127.0.0.1",port,timeout=8)
    try:
        c.request(method,path,headers=headers or {},body=body)
        r=c.getresponse()
        return r.status,r.read(),dict(r.getheaders())
    finally:c.close()
def closed(*ports):
    until=time.monotonic()+6
    while time.monotonic()<until:
        available=True
        for p in ports:
            try:
                with socket.create_connection(("127.0.0.1",p),timeout=.2):available=False
            except OSError:pass
        if available:return True
        time.sleep(.05)
    return False
def html(status,data,h,heading):
    check(status==200 and h["Content-Type"]=="text/html; charset=utf-8")
    content=data.decode()
    check("<h1>"+heading+"</h1>" in content)
    css=re.search(r"<style>(.*?)</style>",content,re.S).group(1).encode()
    hash=base64.b64encode(hashlib.sha256(css).digest()).decode()
    check(h["Content-Security-Policy"]==f"default-src 'none'; style-src 'sha256-{hash}'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'")
    check(h["Cache-Control"]=="no-store" and h["X-Content-Type-Options"]=="nosniff" and h["Cross-Origin-Resource-Policy"]=="same-origin" and h["Referrer-Policy"]=="no-referrer")
    check('<script' not in content and '<img' not in content and int(h["Content-Length"])==len(data))
    return content
with tempfile.TemporaryDirectory() as tmp:
    root=pathlib.Path(tmp);project,backend,dev,store,env=fixture(root/"app")
    origin=f"http://127.0.0.1:{dev}";contract=project/"ui/contracts.json"
    parsed=json.loads(contract.read_text())
    check(len(parsed["endpoints"])==4 and parsed["endpoints"][3]["contentType"]=="text/html" and parsed["endpoints"][3]["path"]=="/page/{id}")
    check(all("contentType" not in e for e in parsed["endpoints"][:3]))
    def reject(e,reason,port=dev):
        r=subprocess.run([CLI,"dev",project,"--port",str(port)],env=e,capture_output=True,text=True,timeout=20)
        check(r.returncode!=0 and reason in r.stderr+r.stdout,(reason,r.stderr,r.stdout))
    reject({k:v for k,v in env.items() if k!="TERN_ALLOW_LISTEN"},"explicit operator grant required")
    reject({k:v for k,v in env.items() if k!="TERN_ALLOW_DB_STORE"},"explicit TERN_ALLOW_DB_STORE")
    reject(env,"ports must differ",backend)
    original=contract.read_bytes()
    for media in ["text/xml","application/json",None]:
        tampered=json.loads(original);tampered["endpoints"][3]["contentType"]=media
        contract.write_text(json.dumps(tampered));reject(env,"stale ui/contracts.json")
    contract.write_bytes(original)
    manifest=project/"ternscript.toml";old_man=manifest.read_bytes()
    manifest.write_bytes(old_man+b"\nnetwork_bearer=true\n");reject(env,"does not proxy bearer or TLS");manifest.write_bytes(old_man)
    check(closed(dev,backend))
    before=snapshot(project)
    with running([CLI,"dev",project,"--port",str(dev)],env,root/"write.log",origin):
        status,body,h=req(dev,"/")
        check(status==200 and b"Open the server-rendered note" in body and "'wasm-unsafe-eval'" in h["Content-Security-Policy"])
        check(req(dev,"/app.wasm")[0]==200)
        check(req(dev,"/contracts.json")[1]==original)
        page=html(*req(dev,"/page/42"),"Saved note #42")
        check("No note saved yet." in page)
        # All anti-cross-origin and strict target checks still apply to HTML.
        for path in ["/page/01","/page/-1","/page/9223372036854775808","/page/42?x=1","/page/%34%32","/page/42/other","/server.tern","/store/notes.terndb","/dev_media.mjs","/dev.mjs"]:
            check(req(dev,path)[0]==404,path)
        for headers in [{"Host":"evil.example"},{"Origin":"https://evil.example"},{"Sec-Fetch-Site":"cross-site"},{"Sec-Fetch-Site":"same-site"}]:
            check(req(dev,"/page/42",headers=headers)[0]==403,headers)
        check(req(dev,"/page/42",body=b"{}")[0]==400)
        check(req(dev,"/page/42",method="POST",headers={"Origin":origin,"Content-Type":"application/json"},body=b"{}")[0]==404)
        # Actual compiled Wasm notes app writes through JSON contract.
        subprocess.run(["node",ROOT/"tests/test_dev_ui.mjs",origin,"write"],check=True,timeout=12);check(True)
        page=html(*req(dev,"/page/42"),"Saved note #42")
        check("Dev: Unicode 🌊 &lt;b&gt;literal&lt;/b&gt; O&#39;Reilly" in page and "<b>literal</b>" not in page)
        status,body,h=req(dev,"/notes/42")
        check(status==200 and h["Content-Type"]=="application/json" and json.loads(body)=="Dev: Unicode 🌊 <b>literal</b> O'Reilly")
        check("'wasm-unsafe-eval'" in h["Content-Security-Policy"])
        # Change another record through allowed JSON; long Unicode note renders
        # bounded prefix rather than overflowing SSR paragraph.
        long="🌊"*1200
        status,body,h=req(dev,"/notes/7","POST",{"Origin":origin,"Content-Type":"application/json"},json.dumps({"text":long},ensure_ascii=False).encode())
        check(status==200 and json.loads(body)==long)
        page=html(*req(dev,"/page/7"),"Saved note #7")
        check("🌊"*1024 in page and "🌊"*1025 not in page and "first 1024 Unicode scalars" in page)
        check(req(dev,"/notes/42","POST",{"Content-Type":"application/json"},b'{"text":"denied"}')[0]==403)
        check(snapshot(project)==before)
    check(closed(dev,backend))
    with running([CLI,"dev",project,"--port",str(dev)],env,root/"read.log",origin):
        subprocess.run(["node",ROOT/"tests/test_dev_ui.mjs",origin,"read"],check=True,timeout=12);check(True)
        check("Dev: Unicode" in html(*req(dev,"/page/42"),"Saved note #42"))
        check(json.loads(req(dev,"/version/0")[1])==1)
        check(snapshot(project)==before)
    check(closed(dev,backend) and any(store.iterdir()))
    # Exact backend cap includes final HTML response; supervisor drains it.
    source=project/"server.tern";source.write_text(source.read_text().replace(",100,",",2,"))
    refresh(project)
    with running([CLI,"dev",project,"--port",str(dev),"--bounded"],env,root/"cap.log",origin) as proc:
        check(req(dev,"/version/0")[0]==200)
        check("Dev: Unicode" in html(*req(dev,"/page/42"),"Saved note #42"))
        check(proc.wait(timeout=8)==0,(root/"cap.log").read_text())
    check(closed(dev,backend))
print(f"PASS {checks} actual hybrid SSR/Wasm/typed JSON dev and security/lifecycle checks")
