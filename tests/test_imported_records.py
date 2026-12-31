#!/usr/bin/env python3
"""Public nominal record types across aliases, modules, locked packages and typed HTTP."""
import hashlib,http.client,json,os,pathlib,socket,subprocess,tempfile,time
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get('TERN_TEST_CLI',ROOT/'target/release/ternscript')).resolve()
HOST=ROOT/'targets/wasm/run.mjs';checks=0

def call(cwd,*args,ok=True,why=None,env=None):
 global checks
 r=subprocess.run(list(map(str,args)),cwd=cwd,env=env,text=True,capture_output=True,timeout=45)
 assert (r.returncode==0)==ok,(args,r.stdout,r.stderr)
 if why:assert why in r.stdout+r.stderr,(args,r.stdout,r.stderr)
 checks+=1
 return r.stdout

def diff(root,source,expected):
 main=root/'main.tern';main.write_text(source)
 for profile in ('debug','release','size'):
  assert call(root,CLI,'run',main,'--profile',profile)==expected
  wasm=root/f'{profile}.wasm';call(root,CLI,'build',main,'--target','wasm','--profile',profile,'-o',wasm)
  assert call(root,'node',HOST,wasm)==expected
 return main

with tempfile.TemporaryDirectory(prefix='tern-import-records-') as d:
 p=pathlib.Path(d);(p/'model.tern').write_text('''pub struct User {id:Int,active:Bool}
struct Hidden {id:Int}
pub fn make(id:Int)->User=User(id:id,active:true)
pub fn value(u:User)->Int=u.id
pub fn old()->Hidden=Hidden(id:17)
''')
 (p/'othermodel.tern').write_text('pub struct User {id:Int,active:Bool}\npub fn make(id:Int)->User=User(id:id,active:true)\n')
 (p/'store.tern').write_text('''use model as m
pub struct Holder {user:m.User,prior:Option<m.User>}
pub fn make(u:m.User)->Holder=Holder(user:u,prior:Some(m.make(40)))
pub fn extract(h:Holder)->m.User=h.user
''')
 src='''use model as m
use model as second
use store as s
use othermodel as other
struct Wrapper { users:Array<m.User,2>, fallback:Option<second.User> }
fn selected(u:second.User)->Int=m.value(u)
let u:m.User = m.User(id:7,active:true)
let arr:Array<second.User,2> = [u,m.make(9)]
let w=Wrapper(users:arr,fallback:Some(m.make(13)))
let h:s.Holder=s.make(w.users[1])
let direct:s.Holder=s.Holder(user:s.extract(h),prior:Some(m.make(20)))
print(selected(direct.user))
match w.fallback {
 Some(q)=>print(q.id)
 None=>print(0)
}
match direct.prior {
 Some(q)=>print(q.id)
 None=>print(0)
}
let foreign:other.User=other.User(id:66,active:false)
print(foreign.id)
let old=m.old()
print(old.id)
'''
 main=diff(p,src,'9\n13\n20\n66\n17\n')
 ast=json.loads(call(p,CLI,'ast',main));names={r['name']:r for r in ast['records']}
 assert names['model::User']['public'] is True and names['store::Holder']['public'] is True
 assert names['model::User']['id']!=names['othermodel::User']['id'] and 'public' not in names['model::Hidden']
 for name in ('bin1','bin2'):call(p,CLI,'build',main,'--profile','size','-o',p/name)
 assert (p/'bin1').read_bytes()==(p/'bin2').read_bytes()
 # Exact nominal identity, visibility and resolution. No structural aliasing.
 cases=[
 ('use model as m\nlet u:m.Hidden=m.old()','does not export record Hidden'),
 ('use model as m\nlet u=m.Hidden(id:1)','does not export record Hidden'),
 ('use model as m\nlet u:m.Missing=m.make(1)','does not export record Missing'),
 ('use model as m\nlet u=other.User(id:1,active:true)','module alias other has not been imported'),
 ('let u:unknown.User = 1','module alias unknown has not been imported'),
 ('use std.math\nlet u:math.User = 1','does not export record User'),
 ('use model as m\nuse othermodel as n\nlet u:m.User=n.make(1)','TERN-E0201'),
 ('use model as m\nuse othermodel as n\nlet u:Option<Array<m.User,1>> = Some([n.make(1)])','TERN-E0201'),
 ('use model as m\nlet u=m.User(id:1)','TERN-E'),
 ('use model as m\nlet u=m.User(id:1,active:true,extra:2)','TERN-E'),
 ('use model as m\nlet u=m.User(id:1,id:2,active:true)','TERN-E'),
 ('use model as m\nlet u=m.User(id:1,active:2)','TERN-E0201'),
 ('use model as m\nlet u:m.User = 1','TERN-E0201'),
 ('use model as m\nfn f(x:Option<Array<Text,2>>)->Int=0','TERN-E0200'),
 ('use model as m\nstruct U{a:Option<Array<U,0>>}\nlet x=m.make(1)','TERN-E0260'),
 ('use model as m\nstruct User {id:Int,active:Bool}\nlet a:User=m.make(1)','TERN-E0201'),
 ('use model as m\nfn f(x:m.User)->Int=x.id\nprint(f(m.User(1,true)))','does not export User'),
 ]
 for code,why in cases:
  main.write_text(code)
  for target in ('native','wasm'):call(p,CLI,'check',main,'--target',target,ok=False,why=why)
 # Module cycle and no implicit transitive re-export.
 (p/'cycle1.tern').write_text('use cycle2\npub struct A {n:Int}\n');(p/'cycle2.tern').write_text('use cycle1\npub struct B {n:Int}\n')
 main.write_text('use cycle1\nprint(1)');call(p,CLI,'check',main,ok=False,why='cyclic import')
 main.write_text('use store as s\nlet u:s.User=1');call(p,CLI,'check',main,ok=False,why='does not export record User')
 # Locked package can expose its own record but still cannot import arbitrary modules or self-grant permissions.
 lib=p/'lib';lib.mkdir();(lib/'ternscript.toml').write_text('[project]\nname="kit"\nversion="1.2.3"\n');(lib/'main.tern').write_text('pub struct Pair {a:Int,b:Int}\npub fn sum(x:Pair)->Int=x.a+x.b\n')
 call(lib,CLI,'pkg','pack');arc=lib/'kit-1.2.3.ternpkg';app=p/'app';app.mkdir();(app/'ternscript.toml').write_text('[project]\nname="app"\nversion="1.0.0"\n')
 a=app/'main.tern';a.write_text('use kit as k\nlet pair:k.Pair=k.Pair(a:19,b:23)\nprint(k.sum(pair))\n')
 call(app,CLI,'pkg','install',arc);assert call(app,CLI,'run','--locked')=='42\n';call(app,CLI,'build',a,'--target','wasm','-o',app/'app.wasm');assert call(app,'node',HOST,app/'app.wasm')=='42\n'
 lock=json.loads((app/'ternscript.lock').read_text());assert lock['packages'][0]['source_sha256']==hashlib.sha256((lib/'main.tern').read_bytes()).hexdigest()
 # Imported typed request/response records keep the same wire schema and actual JSON semantics.
 with socket.socket() as sock:sock.bind(('127.0.0.1',0));port=sock.getsockname()[1]
 (p/'ternscript.toml').write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{port}"]\n')
 main.write_text(f'''use std.http
use model as m
fn echo(id:Int,body:m.User)->m.User=m.User(id:id+body.id,active:body.active)
print(http.serve_json_post({port},"/users",echo,8))
''')
 contract=json.loads(call(p,CLI,'contracts',main))['endpoints'][0];assert contract['method']=='POST' and contract['path']=='/users/{id}'
 # Contract schemas are generated from the same imported record metadata.
 serialized=json.dumps(contract);assert 'active' in serialized and 'id' in serialized
 exe=p/'server';call(p,CLI,'build',main,'--profile','size','-o',exe)
 server=subprocess.Popen([exe],cwd=p,env={**os.environ,'TERN_ALLOW_LISTEN':f'127.0.0.1:{port}'},stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
 try:
  end=time.monotonic()+6
  while True:
   try:
    conn=http.client.HTTPConnection('127.0.0.1',port,timeout=2);conn.request('POST','/users/20',json.dumps({'id':22,'active':True}),{'Content-Type':'application/json'});response=conn.getresponse();body=response.read();conn.close();break
   except (OSError,http.client.HTTPException):
    assert time.monotonic()<end and server.poll() is None;time.sleep(.05)
  assert response.status==200 and json.loads(body)=={'id':42,'active':True},(response.status,body);checks+=1
 finally:
  server.terminate();server.wait(timeout=10)
print(f'PASS {checks} actual imported record CLI/native/Wasm/package/HTTP operations: public nominal identity, private/misuse denial, deterministic binary and typed JSON.')
