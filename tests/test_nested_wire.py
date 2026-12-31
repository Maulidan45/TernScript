#!/usr/bin/env python3
import pathlib,tempfile,subprocess,os,json,socket,http.client
ROOT=pathlib.Path(__file__).resolve().parents[1];CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
n=0
def check(cond,detail=None):
 global n
 assert cond,detail;n+=1
with tempfile.TemporaryDirectory() as d:
 p=pathlib.Path(d);b=p/"backend";b.mkdir();ui=p/"ui";ui.mkdir()
 with socket.socket() as s:s.bind(("127.0.0.1",0));port=s.getsockname()[1]
 src=b/"main.tern";exe=b/"server"
 invalid=[
 '{"points":[{"x":1,"active":true,"x":2},{"x":2,"active":false}],"selected":null,"outcome":{"ok":{"x":1,"active":true}},"empty":[]}',
 '{"points":[{"x":1,"active":true,"\\u0078":2},{"x":2,"active":false}],"selected":null,"outcome":{"ok":{"x":1,"active":true}},"empty":[]}',
 '{"points":[{"x":1,"active":true}],"selected":null,"outcome":{"ok":{"x":1,"active":true}},"empty":[]}',
 '{"points":[{"x":1,"active":true},{"x":2,"active":false}],"selected":{"x":1},"outcome":{"ok":{"x":1,"active":true}},"empty":[]}',
 '{"points":[{"x":1,"active":true},{"x":2,"active":false}],"selected":null,"outcome":{"ok":{"x":1,"active":true},"err":{"weight":1.25,"retry":false}},"empty":[]}',
 '{"points":[{"x":1,"active":true},{"x":2,"active":false}],"selected":null,"outcome":{},"empty":[]}',
 '{"points":[{"x":1.0,"active":true},{"x":2,"active":false}],"selected":null,"outcome":{"ok":{"x":1,"active":true}},"empty":[]}',
 '{"points":[{"x":9223372036854775808,"active":true},{"x":2,"active":false}],"selected":null,"outcome":{"ok":{"x":1,"active":true}},"empty":[]}',
 '{"points":[{"x":1,"active":1},{"x":2,"active":false}],"selected":null,"outcome":{"ok":{"x":1,"active":true}},"empty":[]}',
 '{"points":[{"x":1,"active":true},{"x":2,"active":false}],"selected":null,"outcome":{"err":{"weight":1e999,"retry":false}},"empty":[]}',
 '{"points":[{"x":1,"active":true},{"x":2,"active":false}],"selected":null,"outcome":{"ok":{"x":1,"active":true}},"empty":[1]}',
 '{"points":[{"x":1,"active":true},{"x":2,"active":false}],"selected":null,"outcome":{"ok":{"x":1,"active":true}},"empty":[],"extra":1}',
 '{"points":[{"x":1,"active":true},{"x":2,"active":false}],"selected":null,"outcome":{"err":{"weight":1.25,"retry":true,"retry":false}},"empty":[]}',
 '[]','{"point":'+("["*40)+("]"*40)+'}',
 ]
 # 2 direct valid inputs + 2 frontend inputs + invalid requests.
 limit=len(invalid)+4
 src.write_text((ROOT/"examples/nested_contract/main.tern").read_text().replace("8095",str(port)).replace("echo,10",f"echo,{limit}"))
 (b/"ternscript.toml").write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{port}"]\n')
 contract=ui/"contracts.json";contract.write_bytes(subprocess.check_output([CLI,"contracts",src]))
 schema=json.loads(contract.read_bytes())["endpoints"][0]["requestBody"]
 check(schema["properties"]["points"]["items"]["properties"]["x"]["type"]=="integer")
 check("anyOf" in schema["properties"]["selected"] and "oneOf" in schema["properties"]["outcome"])
 subprocess.run([CLI,"build",src,"-o",exe],check=True)
 f=ui/"main.tern";f.write_text((ROOT/"examples/nested_contract/ui/main.tern").read_text())
 (ui/"ternscript.toml").write_text((ROOT/"examples/nested_contract/ui/ternscript.toml").read_text())
 wasm=ui/"app.wasm";subprocess.run([CLI,"build",f,"--target","wasm","--profile","size","-o",wasm],check=True)
 ctx=json.loads(subprocess.check_output([CLI,"context",f,"--target","wasm"]))
 site=ctx["client_api"]["sites"][0]
 # points 4, selected 3, outcome 5, empty 0 =>12, Reply id + packet =>13.
 check(site["requestWords"]==12 and site["responseWords"]==13,site)
 srv=subprocess.Popen([exe],env={**os.environ,"TERN_ALLOW_LISTEN":f"127.0.0.1:{port}"},stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
 try:
  assert "listening" in srv.stderr.readline()
  def post(v):
   c=http.client.HTTPConnection("127.0.0.1",port,timeout=4)
   c.request("POST","/nested/7",body=v,headers={"Content-Type":"application/json"})
   r=c.getresponse();out=(r.status,r.read());c.close();return out
  for bad in invalid:
   status,body=post(bad);check(status==400,(bad,status,body))
  # preserve signed 64-bit extremes in native transport even though JS frontend limits safe integers
  for selected,outcome in [(None,{"err":{"weight":1.25,"retry":True}}),({"x":9,"active":False},{"ok":{"x":-9223372036854775808,"active":True}})]:
   body={"points":[{"x":9223372036854775807,"active":True},{"x":-7,"active":False}],"selected":selected,"outcome":outcome,"empty":[]}
   status,out=post(json.dumps(body));check(status==200 and json.loads(out)=={"id":7,"packet":body},(status,out))
  subprocess.run(["node",ROOT/"tests/test_nested_wire.mjs",wasm,contract,f"http://127.0.0.1:{port}"],check=True,timeout=15)
  out,err=srv.communicate(timeout=4);check(srv.returncode==0 and out=="handled\n"*4+"0\n",(out,err))
 finally:
  if srv.poll() is None:srv.kill();srv.wait()
# Legacy static JSON routes reject duplicate nested keys rather than returning ambiguous JSON.
with tempfile.TemporaryDirectory() as d:
 p=pathlib.Path(d);src=p/"main.tern";exe=p/"server"
 with socket.socket() as sock:sock.bind(("127.0.0.1",0));port=sock.getsockname()[1]
 quoted=json.dumps('{"nested":{"x":1,"x":2}}')
 src.write_text(f'use std.http\nfn f(id:Int)->Response=http.json(200,{quoted})\nprint(http.serve_api({port},"/x",f,1))')
 (p/"ternscript.toml").write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{port}"]\n')
 subprocess.run([CLI,"build",src,"-o",exe],check=True,stdout=subprocess.DEVNULL)
 srv=subprocess.Popen([exe],env={**os.environ,"TERN_ALLOW_LISTEN":f"127.0.0.1:{port}"},stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
 try:
  assert "listening" in srv.stderr.readline()
  c=http.client.HTTPConnection("127.0.0.1",port,timeout=3);c.request("GET","/x/1");r=c.getresponse();check(r.status==500);r.read();c.close()
  srv.communicate(timeout=4)
 finally:
  if srv.poll() is None:srv.kill();srv.wait()
print(f"{n} actual nested POST/schema/word count and strict request checks passed; live Wasm nested ABI also passed")
