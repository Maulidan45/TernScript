#!/usr/bin/env python3
"""Real compiled owned Text ingress/egress: exact UTF-8 JSON, grants and cleanup."""
import pathlib, subprocess, tempfile, os, socket, json, http.client
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
count=0
def check(ok,detail=None):
 global count
 assert ok,detail
 count+=1
def request(port,path,method,body=None,ctype="application/json"):
 c=http.client.HTTPConnection("127.0.0.1",port,timeout=4)
 c.request(method,path,body=body,headers={"Content-Type":ctype} if body is not None else {})
 r=c.getresponse();b=r.read();status=r.status;ct=r.getheader("Content-Type");c.close()
 return status,b,ct
for post in [False,True]:
 with tempfile.TemporaryDirectory() as d:
  p=pathlib.Path(d);source=p/"main.tern";exe=p/"server"
  with socket.socket() as sock:sock.bind(("127.0.0.1",0));port=sock.getsockname()[1]
  if post:
   program='''use std.http
use std.text
fn handle(id:Int,input:Text)->Text {
 assert(text.live()==1)
 if id==0 {return move(input)}
 if id==2 {
   var big=text.new("a")
   for i in 0..17 {text.append_text(big,big)}
   return move(big)
 }
 let suffix=text.new(" 🌊")
 let msg=text.concat(input,suffix)
 return text.replace(msg,"test","uji")
}
'''
   cases=[("POST","/text/0",json.dumps({"text":'é漢🌊 "x" \\ \t\n'}).encode(),200,'é漢🌊 "x" \\ \t\n'),
          ("POST","/text/1",b'{"text":"test"}',200,"uji 🌊"),
          ("POST","/text/0",b'{"text":""}',200,""),
          ("POST","/text/2",b'{"text":"big"}',500,None),
          ("POST","/text/1",b'{"text":"test"}',200,"uji 🌊")]
   for bad in [b'{"text":"x","text":"y"}',br'{"text":"x","\u0074ext":"y"}',br'{"text":"x\u0000y"}',b'{}',b'[]',b'{"text":4}',b'{"text":null}',b'{"text":"x","extra":1}',br'{"text":"\ud800"}',b'{"text":"\xff"}']:
    cases.append(("POST","/text/0",bad,400,None))
   cases.extend([("POST","/text/0",b'{"text":"'+b'a'*16384+b'"}',413,None),("GET","/text/0",None,405,None),
                  ("POST","/text/0",b'{"text":"ok"}',200,"ok")])
  else:
   program='''use std.http
use std.text
fn handle(id:Int)->Text {
 assert(text.live()==0)
 var t=text.new("Halo 🌊")
 if id==1 {return move(t)}
 text.append(t,"!")
 return text.clone(t)
}
'''
   cases=[("GET","/text/1",None,200,"Halo 🌊"),("GET","/text/2",None,200,"Halo 🌊!"),
          ("POST","/text/0",b'{}',405,None),("GET","/text/-1",None,400,None)]
  method="serve_json_text_post" if post else "serve_json_text"
  source.write_text(program+f'\nprint(http.{method}({port},"/text",handle,{len(cases)+2}))\nassert(text.live()==0)\nprint("released")\n')
  (p/"ternscript.toml").write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{port}"]\n')
  contract=json.loads(subprocess.check_output([CLI,"contracts",source]))["endpoints"][0]
  check(contract["response"]["type"]=="string")
  check(contract["method"]==("POST" if post else "GET"))
  check(contract["requestBody"]==({"type":"object","properties":{"text":{"type":"string"}},"required":["text"],"additionalProperties":False} if post else None))
  subprocess.run([CLI,"build",source,"-o",exe],check=True)
  env={k:v for k,v in os.environ.items() if k!="TERN_ALLOW_LISTEN"}
  denied=subprocess.run([exe],env=env,capture_output=True,text=True,timeout=3)
  check(denied.returncode==0 and denied.stdout=="77\nreleased\n",denied)
  env["TERN_ALLOW_LISTEN"]=f"127.0.0.1:{port}"
  proc=subprocess.Popen([exe],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
  try:
   assert "listening" in proc.stderr.readline()
   check(request(port,"/health","GET")[:2]==(200,b"OK"))
   for method,path,body,status,expected in cases:
    code,b,ct=request(port,path,method,body)
    check(code==status,(method,path,body[:40] if body else None,code,b[:80]))
    if status==200:check(ct=="application/json" and json.loads(b)==expected,(b,expected))
   contract_path=p/"contract.json"
   contract_path.write_text(json.dumps({"schemaVersion":1,"endpoints":[contract]}))
   js=p/"call.mjs"
   js.write_text(f"""import {{ createContractClient }} from {json.dumps((ROOT/"targets/web/contract-client.mjs").as_uri())};
import {{ readFileSync }} from "node:fs";
import {{ strict as assert }} from "node:assert";
const client=createContractClient(JSON.parse(readFileSync({json.dumps(str(contract_path))},"utf8")), "http://127.0.0.1:{port}");
assert.equal(await client.call(0,1,{json.dumps({"text":"test"}) if post else "undefined"}),{json.dumps("uji 🌊" if post else "Halo 🌊")});
""")
   subprocess.run(["node",js],check=True,timeout=8)
   check(True)
   out,err=proc.communicate(timeout=4)
   check(proc.returncode==0 and out=="0\nreleased\n",(out,err))
  finally:
   if proc.poll() is None:proc.kill();proc.wait()
# Text still cannot masquerade as static String or numeric schemas.
for signature,op in [
 ('fn handle(id:Int)->Text=text.new("x")','serve_json'),
 ('fn handle(id:Int)->String="x"','serve_json_text'),
 ('fn handle(id:Int,body:String)->Text=text.new(body)','serve_json_text_post'),
 ('fn handle(id:Int,body:Text)->String="x"','serve_json_text_post'),
 ('fn handle(id:Int,body:Text)->Text=body','serve_json_text_post'),
]:
 with tempfile.TemporaryDirectory() as d:
  p=pathlib.Path(d);source=p/"main.tern"
  source.write_text('use std.http\nuse std.text\n'+signature+f'\nprint(http.{op}(9123,"/x",handle,1))')
  (p/"ternscript.toml").write_text('[permissions]\nnetwork_listen=["127.0.0.1:9123"]\n')
  r=subprocess.run([CLI,"check",source],capture_output=True,text=True)
  check(r.returncode!=0,(signature,op,r))
print(f"{count} live HTTP owned Text/schema/grant/cleanup/rejection checks passed")
