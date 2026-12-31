#!/usr/bin/env python3
import pathlib,tempfile,os,json,socket,subprocess
ROOT=pathlib.Path(__file__).resolve().parents[1];CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
count=0
cases=[
("get","fn handle(id:Int)->Float=1.25","use std.api\nfn done(status:Int,value:Float){print(status)\nprint(value)}\nprint(api.get(\"metric\",7,done))","0\n0\n1.25\n"),
("post","struct Req {units:Int\namount:Float\nflag:Bool}\nstruct Res {units:Int\namount:Float\nflag:Bool}\nfn handle(id:Int,r:Req)->Res=Res(units:r.units+id,amount:r.amount*2.0,flag:!r.flag)",
 "use std.api\nstruct Req {units:Int\namount:Float\nflag:Bool}\nstruct Res {units:Int\namount:Float\nflag:Bool}\nfn done(status:Int,v:Res){print(status)\nprint(v.units)\nprint(v.amount)\nprint(v.flag)}\nprint(api.post(\"metric\",7,Req(units:-3,amount:1.25,flag:true),done))","0\n0\n4\n2.5\nfalse\n")
]
for method,backend,front,expect in cases:
 with tempfile.TemporaryDirectory() as d:
  p=pathlib.Path(d);b=p/"backend";b.mkdir();u=p/"ui";u.mkdir()
  with socket.socket() as s:s.bind(("127.0.0.1",0));port=s.getsockname()[1]
  src=b/"main.tern";exe=b/"app";src.write_text("use std.http\n"+backend+f'\nprint(http.serve_json{"_post" if method=="post" else ""}({port},"/metric",handle,1))')
  (b/"ternscript.toml").write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{port}"]\n')
  contract=u/"contracts.json";contract.write_bytes(subprocess.check_output([CLI,"contracts",src]))
  (u/"ternscript.toml").write_text('[permissions.api_contracts.metric]\ncontract="contracts.json"\nendpoint=0\n')
  f=u/"main.tern";f.write_text(front)
  wasm=u/"app.wasm";subprocess.run([CLI,"build",f,"--target","wasm","-o",wasm],check=True,stdout=subprocess.DEVNULL)
  ctx=json.loads(subprocess.check_output([CLI,"context",f,"--target","wasm"]))
  assert "network.contract" in ctx["effects"]["required"] and len(ctx["client_api"]["sites"])==1
  subprocess.run([CLI,"build",src,"-o",exe],check=True,stdout=subprocess.DEVNULL)
  srv=subprocess.Popen([exe],env={**os.environ,"TERN_ALLOW_LISTEN":f"127.0.0.1:{port}"},stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
  try:
   assert "listening" in srv.stderr.readline()
   subprocess.run(["node",ROOT/"tests/test_api_types.mjs",wasm,contract,f"http://127.0.0.1:{port}","metric",expect],check=True,timeout=8)
   out,err=srv.communicate(timeout=4);assert srv.returncode==0 and out=="0\n",(out,err);count+=1
  finally:
   if srv.poll() is None:srv.kill();srv.wait()
  if method=="get":
   good=(u/"ternscript.toml").read_text()
   def invalid(code=None,manifest=None,target="wasm",err="TERN-E0250"):
    global count
    f.write_text(code if code is not None else front)
    (u/"ternscript.toml").write_text(manifest if manifest is not None else good)
    r=subprocess.run([CLI,"check",f,"--target",target,"--format","json"],capture_output=True,text=True)
    assert r.returncode!=0 and err in r.stdout+r.stderr,(code,manifest,r);count+=1
   invalid(manifest='[permissions]\nui_dom=true',err="TERN-E0403")
   invalid(front.replace('"metric"','"other"'))
   invalid(front.replace('value:Float','value:Int'))
   invalid(front.replace('value:Float','value:String'))
   invalid(front.replace('status:Int,value:Float','value:Float').replace('print(status)\n',''),err="TERN-E0204")
   invalid(front.replace('api.get("metric",7,done)','api.get(alias,7,done)').replace('print(api.get','let alias="metric"\nprint(api.get'))
   invalid(target="native",err="TERN-E0402")
   invalid(manifest=good.replace('contracts.json','../contracts.json'),err="TERN-E0403")
   invalid(manifest=good.replace('endpoint=0','endpoint=63'))
   # Altered method/path/response: compiler checks exact source schemas.
   raw=contract.read_bytes();bad=json.loads(raw);bad["endpoints"][0]["method"]="POST";contract.write_text(json.dumps(bad));invalid()
   bad=json.loads(raw);bad["endpoints"][0]["path"]="https://elsewhere.test/{id}";contract.write_text(json.dumps(bad));invalid()
   bad=json.loads(raw);bad["endpoints"][0]["response"]={"type":"integer"};contract.write_text(json.dumps(bad));invalid()
   contract.unlink();contract.symlink_to(b/"main.tern");invalid();contract.unlink();contract.write_bytes(raw)
print(f"{count} frontend typed API ABI and compile-negative contract checks passed")
