#!/usr/bin/env python3
"""Real native Rustls, private files, TLS verification, no plaintext fallback."""
import pathlib,tempfile,subprocess,os,ssl,http.client,socket,json,secrets,time,hashlib
ROOT=pathlib.Path(__file__).resolve().parents[1];CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
checks=0
def check(ok,detail=None):
 global checks
 assert ok,detail
 checks+=1
def free():
 with socket.socket() as s:s.bind(("127.0.0.1",0));return s.getsockname()[1]
def certkey(directory,name):
 cert=directory/(name+".pem");key=directory/(name+".key")
 subprocess.run(["openssl","req","-x509","-newkey","ec","-pkeyopt","ec_paramgen_curve:prime256v1","-nodes","-days","1","-subj","/CN=localhost","-addext","subjectAltName=DNS:localhost,IP:127.0.0.1","-keyout",key,"-out",cert],check=True,capture_output=True)
 key.chmod(0o600);cert.chmod(0o600)
 return cert,key
def request(port,context,method,path,token=None,body=None):
 conn=http.client.HTTPSConnection("localhost",port,context=context,timeout=5)
 headers={}
 if token is not None:headers["Authorization"]="Bearer "+token
 if body is not None:headers["Content-Type"]="application/json"
 conn.request(method,path,body=body,headers=headers)
 r=conn.getresponse();data=r.read();out=(r.status,data,r.getheader("WWW-Authenticate"))
 conn.close();return out
with tempfile.TemporaryDirectory() as d:
 root=pathlib.Path(d);private=root/"private";private.mkdir(mode=0o700);store=root/"store";store.mkdir(mode=0o700)
 cert,key=certkey(private,"local");other_cert,other_key=certkey(private,"other")
 token=secrets.token_hex(32);token_file=private/"token";token_file.write_text(token+"\n");token_file.chmod(0o600)
 port=free();f=root/"main.tern";exe=root/"server"
 original=(ROOT/"examples/https_notes/main.tern").read_text().replace("8101",str(port))
 # 5 good auth requests + 2 wrong auth + 3 failed TLS handshake + 1 slow handshake + h2-only ALPN + slow TLS header.
 f.write_text(original.replace(",100,",",13,"))
 manifest=f'[permissions]\nnetwork_listen=["127.0.0.1:{port}"]\nnetwork_bearer=true\nnetwork_tls=true\ndatabase_store="notes"\n'
 (root/"ternscript.toml").write_text(manifest)
 contracts=json.loads(subprocess.check_output([CLI,"contracts",f]))
 check(len(contracts["endpoints"])==3 and all(e["transport"]=="https" and e["authentication"]=="bearer" for e in contracts["endpoints"]))
 ctx=json.loads(subprocess.check_output([CLI,"context",f]))
 check("network.tls" in ctx["effects"]["required"] and "network.auth" in ctx["effects"]["required"])
 subprocess.run([CLI,"build",f,"-o",exe],check=True)
 check(token.encode() not in exe.read_bytes() and key.read_bytes() not in exe.read_bytes())
 (root/"ternscript.toml").write_text(manifest.replace("network_tls=true","network_tls=false"))
 r=subprocess.run([CLI,"check",f],capture_output=True,text=True)
 check(r.returncode!=0 and "network_tls" in r.stderr,r.returncode)
 (root/"ternscript.toml").write_text(manifest)
 env={k:v for k,v in os.environ.items() if k not in ("TERN_ALLOW_LISTEN","TERN_HTTP_BEARER_FILE","TERN_HTTP_TLS_CERT_FILE","TERN_HTTP_TLS_KEY_FILE","TERN_HTTP_ACCESS_LOG","TERN_ALLOW_DB","TERN_ALLOW_DB_STORE","TERN_DB_STORE_DIR")}
 env.update(TERN_ALLOW_LISTEN=f"127.0.0.1:{port}",TERN_ALLOW_DB_STORE="notes",TERN_DB_STORE_DIR=str(store),TERN_HTTP_BEARER_FILE=str(token_file),TERN_HTTP_TLS_CERT_FILE=str(cert),TERN_HTTP_TLS_KEY_FILE=str(key))
 def bad(changes):
  e=env.copy()
  for k,v in changes.items():
   if v is None:e.pop(k,None)
   else:e[k]=str(v)
  r=subprocess.run([exe],env=e,capture_output=True,text=True,timeout=3)
  check(r.returncode==0 and r.stdout=="77\n" and "listening" not in r.stderr,(r.returncode,r.stdout))
  check(token not in r.stdout+r.stderr and "PRIVATE KEY" not in r.stdout+r.stderr)
 for name in ["TERN_HTTP_TLS_CERT_FILE","TERN_HTTP_TLS_KEY_FILE","TERN_HTTP_BEARER_FILE"]:
  bad({name:None})
 bad({"TERN_HTTP_TLS_KEY_FILE":other_key});bad({"TERN_HTTP_TLS_CERT_FILE":other_cert})
 bogus=private/"bad";bogus.write_text("not a cert");bogus.chmod(0o600)
 bad({"TERN_HTTP_TLS_CERT_FILE":bogus});bad({"TERN_HTTP_TLS_KEY_FILE":bogus})
 key.chmod(0o644);bad({});key.chmod(0o600)
 link=private/"link";link.symlink_to(key);bad({"TERN_HTTP_TLS_KEY_FILE":link});link.unlink()
 os.link(key,link);bad({});link.unlink()
 bad({"TERN_HTTP_TLS_CERT_FILE":"relative"})
 bad({"TERN_ALLOW_LISTEN":"127.0.0.1:1"})
 env["TERN_HTTP_ACCESS_LOG"]="1"
 proc=subprocess.Popen([exe],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
 try:
  assert "listening" in proc.stderr.readline()
  ctx13=ssl.create_default_context(cafile=str(cert));ctx13.minimum_version=ctx13.maximum_version=ssl.TLSVersion.TLSv1_3
  ctx12=ssl.create_default_context(cafile=str(cert));ctx12.minimum_version=ctx12.maximum_version=ssl.TLSVersion.TLSv1_2
  for ctx_,method,path,auth,body,status,want in [
    (ctx13,"GET","/health",None,None,401,None),
    (ctx12,"POST","/notes/42","0"*64,b'{"text":"unauthorized"}',401,None),
    (ctx13,"GET","/health",token,None,200,"OK"),
    (ctx12,"GET","/count/0",token,None,200,0),
    (ctx13,"POST","/notes/42",token,json.dumps({"text":"TLS 🌊"}).encode(),200,"TLS 🌊"),
    (ctx12,"GET","/notes/42",token,None,200,"TLS 🌊"),
    (ctx13,"GET","/count/0",token,None,200,1),
  ]:
   code,data,challenge=request(port,ctx_,method,path,auth,body)
   check(code==status and (challenge=="Bearer" if status==401 else challenge is None),(method,status,code))
   if status==200:check((data.decode() if path=="/health" else json.loads(data))==want)
   elif status==401:check(data==b"")
  # Peer trust and hostname rejection are client decisions; application not called.
  for context,hostname in [(ssl.create_default_context(),"localhost"),(ctx13,"wrong.example")]:
   with socket.create_connection(("127.0.0.1",port),timeout=5) as raw:
    try:context.wrap_socket(raw,server_hostname=hostname)
    except ssl.SSLCertVerificationError:check(True)
    else:raise AssertionError("untrusted/mismatched TLS unexpectedly accepted")
  # Plaintext to TLS listener: no HTTP response, just TLS alert or close.
  with socket.create_connection(("127.0.0.1",port),timeout=5) as raw:
   raw.sendall(b"GET /health HTTP/1.1\r\nHost: localhost\r\n\r\n")
   try:received=raw.recv(512)
   except ConnectionResetError:received=b""
   check(not received.startswith(b"HTTP/"),received[:8])
  # Slow handshake sends nothing: absolute deadline, not an indefinite block.
  with socket.create_connection(("127.0.0.1",port),timeout=5) as raw:
   tick=time.monotonic()
   check(raw.recv(32)==b"" and 2.0<time.monotonic()-tick<4.9)
  # A valid TLS client with only h2 offered must not get HTTP/1.1 downgrade.
  h2=ssl.create_default_context(cafile=str(cert));h2.set_alpn_protocols(["h2"])
  with socket.create_connection(("127.0.0.1",port),timeout=5) as raw:
   try:h2.wrap_socket(raw,server_hostname="localhost")
   except ssl.SSLError:check(True)
   else:raise AssertionError("unexpected h2-only handshake")
  # Once TLS is established, total header deadline still wins over drip-fed bytes.
  with socket.create_connection(("127.0.0.1",port),timeout=5) as raw:
   with ctx13.wrap_socket(raw,server_hostname="localhost") as secure:
    tick=time.monotonic()
    secure.sendall(b"GET /health HTTP/1.1\r\n")
    time.sleep(1.05);secure.sendall(b"Host: local")
    time.sleep(1.05);secure.sendall(b"host")
    data=secure.recv(8192)
    check(data.startswith(b"HTTP/1.1 408") and 2.5<time.monotonic()-tick<4.9)
  out,err=proc.communicate(timeout=5)
  check(proc.returncode==0 and out=="0\n" and token not in out+err and "PRIVATE KEY" not in out+err)
  records=[json.loads(x) for x in err.splitlines() if x.startswith("{")]
  check(len(records)==13 and sum(x["status"]==0 for x in records)>=4,records)
 finally:
  if proc.poll() is None:proc.kill();proc.wait()
 # No unauthorized persisted writes.
 f.write_text('use std.db\nassert(db.open_store("notes")==0)\nprint(db.query("SELECT count(*) FROM notes"))')
 r=subprocess.run([CLI,"run",f],env=env,capture_output=True,text=True,timeout=10)
 check(r.returncode==0 and r.stdout=="1\n")
 # TLS without bearer: one actual request and frontend metadata requires HTTPS.
 freeport=free();f.write_text(f'use std.http\nfn f(id:Int)->Int=id\nprint(http.serve_routes_tls({freeport},1,"GET","/metric",f))')
 (root/"ternscript.toml").write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{freeport}"]\nnetwork_tls=true\n')
 tls_contract=json.loads(subprocess.check_output([CLI,"contracts",f]))
 check(tls_contract["endpoints"][0]["transport"]=="https" and "authentication" not in tls_contract["endpoints"][0])
 subprocess.run([CLI,"build",f,"-o",exe],check=True)
 proc=subprocess.Popen([exe],env={**env,"TERN_ALLOW_LISTEN":f"127.0.0.1:{freeport}"},stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
 try:
  assert "listening" in proc.stderr.readline()
  check(request(freeport,ctx13,"GET","/metric/42")[:2]==(200,b"42"))
  check(proc.communicate(timeout=4)[0]=="0\n" and proc.returncode==0)
 finally:
  if proc.poll() is None:proc.kill();proc.wait()
 ui=root/"ui";ui.mkdir();(ui/"contracts.json").write_text(json.dumps(tls_contract))
 (ui/"ternscript.toml").write_text('[permissions.api_contracts.metric]\ncontract="contracts.json"\nendpoint=0\n')
 (ui/"main.tern").write_text('use std.api\nfn done(s:Int,v:Int){print(v)}\nprint(api.get("metric",42,done))')
 wasm=ui/"app.wasm";subprocess.run([CLI,"build",ui/"main.tern","--target","wasm","-o",wasm],check=True)
 script=ui/"test.mjs"
 script.write_text(f"""import {{createContractClient}} from {json.dumps((ROOT/"targets/web/contract-client.mjs").as_uri())};
import {{instantiateTern}} from {json.dumps((ROOT/"targets/wasm/tern-host.mjs").as_uri())};
import {{readFileSync}} from "node:fs";
import {{strict as assert}} from "node:assert";
const contract={json.dumps(tls_contract)}, bytes=readFileSync({json.dumps(str(wasm))});
const bad=createContractClient(contract,"http://localhost:{freeport}",()=>{{throw Error("must not call fetch")}});await assert.rejects(bad.call(0,1),/HTTPS origin/);
const grant={{origin:"http://localhost:{freeport}",contract,aliases:{{metric:0}},clientFactory:createContractClient}};
await assert.rejects(instantiateTern(bytes,()=>{{}},null,console.error,grant),/HTTPS origin/);
const downgraded=structuredClone(contract);delete downgraded.endpoints[0].transport;
await assert.rejects(instantiateTern(bytes,()=>{{}},null,console.error,{{...grant,origin:"https://localhost:{freeport}",contract:downgraded}}),/differs/);
let out="", errors=[];
const app=await instantiateTern(bytes,x=>out+=x,null,e=>errors.push(e),{{...grant,origin:"https://localhost:{freeport}",fetchImpl:async()=>new Response("42",{{headers:{{"Content-Type":"application/json"}}}})}});
app.run();for(let i=0;i<80&&!out.includes("42");i++)await new Promise(r=>setTimeout(r,10));
assert.equal(out,"0\\n42\\n");assert.deepEqual(errors,[]);app.dispose();
""")
 subprocess.run(["node",script],check=True,timeout=5);check(True)
print(f"{checks} TLS 1.2/1.3, private material, grant, handshake/timeout/no-downgrade and real HTTP checks passed")
