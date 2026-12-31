#!/usr/bin/env python3
"""Native GET_PAGE dynamic HTML, bounded shared renderer, transport and clients."""
import base64,hashlib,http.client,json,os,pathlib,re,socket,ssl,subprocess,tempfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
BASE={k:v for k,v in os.environ.items() if not k.startswith("TERN_")}
checks=0
def check(ok,detail=None):
    global checks
    assert ok,detail
    checks+=1
def port():
    with socket.socket() as s:
        s.bind(("127.0.0.1",0));return s.getsockname()[1]
def request(p,path,method="GET",body=None,ctx=None,token=None):
    c=http.client.HTTPSConnection("localhost",p,context=ctx,timeout=8) if ctx else http.client.HTTPConnection("127.0.0.1",p,timeout=8)
    headers={}
    if body is not None:headers["Content-Type"]="application/json"
    if token is not None:headers["Authorization"]="Bearer "+token
    try:
        c.request(method,path,body=body,headers=headers)
        r=c.getresponse()
        return r.status,r.read(),dict(r.getheaders())
    finally:c.close()
def html_checks(body,h,title):
    check(h.get("Content-Type")=="text/html; charset=utf-8")
    check(h.get("Cache-Control")=="no-store" and h.get("X-Content-Type-Options")=="nosniff" and h.get("Referrer-Policy")=="no-referrer")
    check(int(h["Content-Length"])==len(body) and len(body)<=65536)
    content=body.decode()
    check("<title>"+title+"</title>" in content and "<h1>"+title+"</h1>" in content,content[:200])
    check("&lt;img src=x onerror=alert(1)&gt; &amp; O&#39;Reilly 🌊" in content and "<img" not in content and "<script" not in content)
    style=re.search(r"<style>(.*?)</style>",content,re.S).group(1).encode()
    hash_csp=base64.b64encode(hashlib.sha256(style).digest()).decode()
    csp=h["Content-Security-Policy"]
    check(csp==f"default-src 'none'; style-src 'sha256-{hash_csp}'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'")
    check(f"style-src 'sha256-{hash_csp}'" in content and "'unsafe-inline'" not in csp)
    check("http://" not in content and "https://" not in content)
    check("Request ID: "+("1" if title.endswith("Home") else "2") in content)
with tempfile.TemporaryDirectory() as d:
    root=pathlib.Path(d);p=port();src=root/"main.tern";manifest=root/"ternscript.toml";exe=root/"server"
    def call(*args,ok=True,env=BASE):
        r=subprocess.run([CLI,*args],cwd=root,env=env,capture_output=True,timeout=30)
        check((r.returncode==0)==ok,(args,r.stderr,r.stdout))
        return r
    original=(ROOT/"examples/server_rendered/main.tern").read_text().replace("8113",str(p))
    # Bounded dynamic validation and final escaped-output expansion.
    malformed=[
        "not JSON",
        '{"title":"a","title":"b","heading":"h","paragraphs":["secret bad data"]}',
        '{"title":"a","heading":"h","paragraphs":["secret bad data"],"extra":1}',
        '{"title":"a","heading":"h","paragraphs":[false]}',
        json.dumps({"title":"a"*129,"heading":"h","paragraphs":["secret bad data"]}),
        json.dumps({"title":"a","heading":"h","paragraphs":["bad\x00control"]}),
        json.dumps({"title":"a","heading":"h","paragraphs":["&"*4096]*4}),
        json.dumps({"title":"a","heading":"h","paragraphs":["x"*4097]}),
        json.dumps({"title":"a","heading":"h","paragraphs":["x"]*17}),
    ]
    bad_branches="\n".join(f"    if id=={10+i} {{ return text.new({json.dumps(raw,ensure_ascii=False)}) }}" for i,raw in enumerate(malformed))
    code=original.replace('    var title=text.new("Native SSR — ")','    print("page callback")\n'+bad_branches+'\n    var title=text.new("Native SSR — ")')
    cases=[
        ("GET","/page/1",None,200,"Native SSR — Home"),
        ("GET","/page/2",None,200,"Native SSR — About"),
        ("GET","/metric/42",None,200,None),
        *[("GET",f"/page/{10+i}",None,500,None) for i in range(len(malformed))],
        ("GET","/metric/8",None,200,None),
        ("GET","/page/01",None,400,None),
        ("GET","/page/-1",None,400,None),
        ("GET","/page/9223372036854775808",None,400,None),
        ("GET","/page/1?x=1",None,400,None),
        ("POST","/page/1",b"{}",405,None),
        ("GET","/page/1",b"{}",400,None),
        ("GET","/source.tern",None,404,None),
        ("GET","/health",None,200,None),
    ]
    src.write_text(code.replace(",100,",f",{len(cases)},"))
    manifest.write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{p}"]\n')
    contract=call("contracts",src).stdout
    parsed=json.loads(contract)
    page,metric=parsed["endpoints"]
    check(page["contentType"]=="text/html" and page["method"]=="GET" and page["path"]=="/page/{id}" and page["requestBody"] is None and page["response"]=={"type":"string"})
    check("contentType" not in metric and metric["path"]=="/metric/{id}")
    call("build",src,"-o",exe)
    no_grant=subprocess.run([exe],env=BASE,capture_output=True,text=True,timeout=3)
    check(no_grant.stdout=="77\n" and "listening" not in no_grant.stderr)
    env={**BASE,"TERN_ALLOW_LISTEN":f"127.0.0.1:{p}","TERN_HTTP_ACCESS_LOG":"1"}
    for workers in [1,4]:
        proc=subprocess.Popen([exe],env={**env,"TERN_HTTP_WORKERS":str(workers)},stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
        try:
            check("listening" in proc.stderr.readline())
            for method,path,body,status,title in cases:
                actual,resp,h=request(p,path,method,body)
                check(actual==status,(path,actual,resp[:200]))
                if title:html_checks(resp,h,title)
                elif status==500:check(resp==b"Internal Server Error" and h["Content-Type"].startswith("text/plain") and "Content-Security-Policy" not in h)
                elif status==200 and path.startswith("/metric/"):check(json.loads(resp)==int(path.split("/")[-1]) and h["Content-Type"]=="application/json")
                elif status==405:check(h["Allow"]=="GET")
                elif status==200:check(resp==b"OK")
            out,err=proc.communicate(timeout=6)
            check(proc.returncode==0 and out.splitlines().count("page callback")==2+len(malformed) and out.splitlines()[-1]=="0",(out,err))
            check(len([line for line in err.splitlines() if line.startswith("{")])==len(cases))
            check("secret bad data" not in err and "onerror" not in err and "bad control" not in out)
        finally:
            if proc.poll() is None:proc.kill();proc.wait()
    # Compile-time same-prefix duplicate, wrong types, no manifest.
    manifest_bytes=manifest.read_bytes()
    for edit in [
        original.replace('"GET","/metric",metric','"GET","/page",metric'),
        original.replace('"GET_PAGE","/page",page','"GET_PAGE","/page",metric'),
        original.replace('fn page(id:Int)->Text','fn page(id:Int,extra:Int)->Text'),
    ]:
        src.write_text(edit);call("check",src,ok=False)
    src.write_text(original);manifest.unlink();call("check",src,ok=False);manifest.write_bytes(manifest_bytes)
    # HTML contract cannot bind to JSON Wasm APIs or JS client.
    ui=root/"ui";ui.mkdir()
    (ui/"contracts.json").write_bytes(contract)
    (ui/"main.tern").write_text('use std.api\nuse std.text\nfn done(status:Int,body:Text) {text.print(body)}\nassert(api.get_text("read",1,done)==0)\n')
    (ui/"ternscript.toml").write_text('[permissions.api_contracts.read]\ncontract="contracts.json"\nendpoint=0\n')
    r=call("check",ui/"main.tern","--target","wasm",ok=False)
    check(b"HTML or non-JSON contracts" in r.stderr,r.stderr)
    js=root/"reject.mjs"
    js.write_text(f'''import {{createContractClient}} from {json.dumps((ROOT/"targets/web/contract-client.mjs").as_uri())};
import fs from "node:fs";let touched=false;
const contract=JSON.parse(fs.readFileSync({json.dumps(str(ui/"contracts.json"))},"utf8"));
const client=createContractClient(contract,"http://127.0.0.1:{p}",()=>{{touched=true;throw Error("unexpected fetch")}})
try{{await client.call(0,1);process.exit(2)}}catch(e){{if(!String(e).includes("HTML or non-JSON")||touched)process.exit(3)}}
''')
    subprocess.run(["node",js],check=True,timeout=5);check(True)
    (root/"server.tern").write_text(original)
    stale=json.loads(call("contracts",root/"server.tern").stdout)
    stale["endpoints"][0]["contentType"]="text/xml"
    (ui/"contracts.json").write_text(json.dumps(stale))
    r=call("dev",root,"--port",str(port()),ok=False,env=env)
    check(b"stale ui/contracts.json" in r.stderr,r.stderr)
    # Runtime TLS+bearing same transport, authorization before page callbacks.
    private=root/"private";private.mkdir(mode=0o700)
    key=private/"key.pem";cert=private/"cert.pem";tokenfile=private/"token";token="a"*64
    subprocess.run(["openssl","req","-x509","-newkey","ec","-pkeyopt","ec_paramgen_curve:prime256v1","-nodes","-days","1","-subj","/CN=localhost","-addext","subjectAltName=DNS:localhost,IP:127.0.0.1","-keyout",key,"-out",cert],capture_output=True,check=True)
    key.chmod(0o600);cert.chmod(0o600);tokenfile.write_text(token+"\n");tokenfile.chmod(0o600)
    src.write_text(code.replace("http.serve_routes(","http.serve_routes_tls_auth(").replace(",100,",",4,"))
    manifest.write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{p}"]\nnetwork_bearer=true\nnetwork_tls=true\n')
    protected=json.loads(call("contracts",src).stdout)
    check(protected["endpoints"][0]["authentication"]=="bearer" and protected["endpoints"][0]["transport"]=="https" and protected["endpoints"][0]["contentType"]=="text/html")
    call("build",src,"-o",exe)
    secured={**env,"TERN_HTTP_TLS_CERT_FILE":str(cert),"TERN_HTTP_TLS_KEY_FILE":str(key),"TERN_HTTP_BEARER_FILE":str(tokenfile),"TERN_HTTP_WORKERS":"4"}
    ctx=ssl.create_default_context(cafile=str(cert))
    proc=subprocess.Popen([exe],env=secured,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
    try:
        check("listening" in proc.stderr.readline())
        for bad in [None,"b"*64]:
            status,resp,h=request(p,"/page/1",ctx=ctx,token=bad)
            check(status==401 and resp==b"" and h["WWW-Authenticate"]=="Bearer")
        status,resp,h=request(p,"/page/1",ctx=ctx,token=token)
        check(status==200);html_checks(resp,h,"Native SSR — Home")
        status,resp,h=request(p,"/metric/42",ctx=ctx,token=token)
        check(status==200 and json.loads(resp)==42 and h["Content-Type"]=="application/json")
        out,err=proc.communicate(timeout=6)
        check(proc.returncode==0 and out=="page callback\n0\n" and token not in err)
    finally:
        if proc.poll() is None:proc.kill();proc.wait()
    # Shared-core refactor must preserve all actual alpha.37 static preview bytes.
    static=root/"static";call("ssg",ROOT/"examples/static_site/main.tern","-o",static)
    for file in static.iterdir():
        check(file.read_bytes()==(ROOT/"examples/static_site/generated"/file.name).read_bytes(),file.name)
print(f"PASS {checks} native SSR, escaped rendering, bounded HTML, contracts, TLS and authorization checks")
