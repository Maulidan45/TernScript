#!/usr/bin/env python3
"""Bounded integration tests: real native backend, real Wasm UI, gateway."""
import os,pathlib,subprocess,tempfile,socket,time,json,http.client,shutil,sys
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get('TERN_CLI',ROOT/'target/release/ternscript')).resolve()
token='a'*64
def port():
 with socket.socket() as s:s.bind(('127.0.0.1',0));return s.getsockname()[1]
def run(*args,ok=True,env=None):
 p=subprocess.run([str(x) for x in args],env=env,capture_output=True,text=True,timeout=90)
 assert (p.returncode==0)==ok,(args,p.returncode,p.stdout,p.stderr)
 return p
def req(p,method,path,body=None,key=None):
 h={}
 if body is not None: h['Content-Type']='application/json';body=json.dumps(body).encode()
 if key is not None:h['Authorization']='Bearer '+key
 c=http.client.HTTPConnection('127.0.0.1',p,timeout=3)
 try:
  c.request(method,path,body,h);r=c.getresponse();return r.status,r.read(),dict(r.getheaders())
 finally:c.close()
def start(bundle,store=None,long_run=False):
 p=port();env={'PATH':os.environ['PATH'],'PORT':str(p),'TERN_DEPLOY_BEARER':token}
 if store:env['TERN_DEPLOY_STORE_DIR']=str(store)
 if long_run:env['TERN_DEPLOY_LONG_RUN']='1'
 child=subprocess.Popen(['node',bundle/'gateway.mjs'],cwd=bundle,env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
 for _ in range(100):
  if child.poll() is not None:raise AssertionError(child.communicate())
  try:
   if req(p,'GET','/healthz')[0]==200:return child,p
  except (ConnectionError,OSError):pass
  time.sleep(.1)
 child.kill();raise AssertionError(child.communicate())
def stop(c):
 c.terminate()
 try:c.communicate(timeout=8)
 except subprocess.TimeoutExpired:c.kill();c.communicate();raise
 assert c.returncode==0,c.returncode
with tempfile.TemporaryDirectory(prefix='tern-deploy-') as td:
 td=pathlib.Path(td);v=td/'vercel';r=td/'railway';d=td/'docker'
 for t,dest in [('vercel',v),('railway',r),('docker',d)]:
  run(CLI,'deploy',ROOT/'examples/deploy_preview','--target',t,'-o',dest)
  assert (dest/'app-native').read_bytes()[:4]==b'\x7fELF'
  assert (dest/'public/app.wasm').read_bytes()[:4]==b'\0asm'
  assert 'LLVM' not in run('ldd',dest/'app-native').stdout
  assert (dest/'Dockerfile').is_file()
  assert not any(x.name.startswith('.env') for x in dest.rglob('*'))
 assert json.loads((v/'vercel.json').read_text())['framework']=='container'
 assert json.loads((r/'railway.json').read_text())['build']['builder']=='DOCKERFILE'
 run(CLI,'deploy',ROOT/'examples/deploy_preview','--target','invalid','-o',td/'invalid',ok=False)
 run(CLI,'deploy',ROOT/'examples/deploy_preview','--target','vercel','-o',v,ok=False)
 run(CLI,'deploy',ROOT/'examples/deploy_notes','--target','vercel','-o',td/'denied-state',ok=False)
 run(CLI,'deploy',ROOT/'examples/todo','--target','docker','-o',td/'denied-open',ok=False)
 for target in [v,r,d]:
  proc,p=start(target)
  try:
   status,body,h=req(p,'GET','/');assert status==200 and b'TernScript' in body and 'Content-Security-Policy' in h
   assert req(p,'GET','/app.wasm')[1][:4]==b'\0asm'
   assert req(p,'GET','/api/double/21')[0]==401
   assert req(p,'GET','/api/double/21',key='b'*64)[0]==401
   status,b,_=req(p,'GET','/api/double/21',key=token);assert status==200 and json.loads(b)==42,(status,b)
   assert req(p,'GET','/api/double/9223372036854775808',key=token)[0]==400
   assert req(p,'GET','/api/double/021',key=token)[0]==404
   assert req(p,'GET','/api/double/21?x=y',key=token)[0]==400
   assert req(p,'GET','/../deployment.json',key=token)[0]==404
   assert req(p,'GET','/deployment.json',key=token)[0]==404
   assert req(p,'GET','/api/health',key=token)[0]==404
   assert req(p,'POST','/api/double/21',{'x':1},token)[0]==404
   # No bearer or token in public assets.
   assert all(token.encode() not in f.read_bytes() for f in (target/'public').iterdir())
   if os.environ.get('TERN_DEPLOY_SKIP_BROWSER')!='1' and target==v:
    run('node',ROOT/'tests/deploy_browser_alpha80.mjs',str(p),token)
  finally:stop(proc)
 # External DB preview must be granted, read-only, nonfatal, and bearer-protected.
 cloud=td/'firestore'
 run(CLI,'deploy',ROOT/'examples/deploy_firestore','--target','vercel','-o',cloud)
 cfg=json.loads((cloud/'deployment.json').read_text());assert cfg['firestore']=={'project':'tern-local-test','auth':'iam_oauth','write':False,'delete':False}
 run('node',cloud/'gateway.mjs',ok=False,env={'PATH':os.environ['PATH'],'PORT':str(port()),'TERN_DEPLOY_BEARER':token})
 # No external call is made: a missing credential fails at startup.
 for name,change,manifestChange in [
  ('missing-grant',lambda a:a,lambda a:a.replace('database_firestore_cloud_http_read = true','')),
  ('fatal-handler',lambda a:a.replace('return db.firestore_cloud_try_get_int("scores","probe")','return Ok(db.firestore_cloud_get_int("scores","probe"))'),lambda a:a),
  ('open-http',lambda a:a.replace('serve_routes_auth','serve_routes'),lambda a:a),
  ('write-http',lambda a:a.replace('if id==1 {return db.firestore_cloud_try_get_int','if id==1 {db.firestore_cloud_insert_int("scores","probe",42)\nreturn db.firestore_cloud_try_get_int'),lambda a:a+'\ndatabase_firestore_cloud_write=true\n')]:
  src=td/name;shutil.copytree(ROOT/'examples/deploy_firestore',src)
  a=src/'server.tern';a.write_text(change(a.read_text()))
  m=src/'ternscript.toml';m.write_text(manifestChange(m.read_text()))
  run(CLI,'check',a,ok=False)
  # Extended lifetime is explicit in the source AND gateway config.
 long_src=td/'long-src';shutil.copytree(ROOT/'examples/deploy_preview',long_src)
 long_file=long_src/'server.tern'
 long_file.write_text(long_file.read_text().replace('8148,10000,','8148,10005,'))
 long_bundle=td/'long-bundle'
 run(CLI,'deploy',long_src,'--target','docker','-o',long_bundle)
 run('node',long_bundle/'gateway.mjs',ok=False,env={'PATH':os.environ['PATH'],'PORT':str(port()),'TERN_DEPLOY_BEARER':token,'TERN_DEPLOY_LONG_RUN':'01'})
 run('node',long_bundle/'gateway.mjs',ok=False,env={'PATH':os.environ['PATH'],'PORT':str(port()),'TERN_DEPLOY_BEARER':token})
 proc,p=start(long_bundle,long_run=True)
 try:
  assert req(p,'GET','/api/double/21',key=token)[:2]==(200,b'42')
  assert req(p,'GET','/api/double/21',key='b'*64)[0]==401
 finally:stop(proc)
 notes=td/'notes'
 run(CLI,'deploy',ROOT/'examples/deploy_notes','--target','railway','-o',notes)
 store=td/'store';store.mkdir(mode=0o700)
 proc,p=start(notes,store)
 try:
  status,b,_=req(p,'POST','/api/notes/42',{'text':'halo 🌊'},token);assert status==200 and json.loads(b)=='halo 🌊',(status,b)
  assert req(p,'GET','/api/notes/42',key='b'*64)[0]==401
 finally:stop(proc)
 proc,p=start(notes,store)
 try:
  status,b,_=req(p,'GET','/api/notes/42',key=token);assert status==200 and json.loads(b)=='halo 🌊',(status,b)
 finally:stop(proc)
 store.chmod(0o755)
 for env in [{'PORT':'1e4','TERN_DEPLOY_BEARER':token},{'PORT':str(port()),'TERN_DEPLOY_BEARER':'bad'},{'PORT':str(port()),'TERN_DEPLOY_BEARER':token,'TERN_DEPLOY_BIND':'0.0.0.0'},{'PORT':str(port()),'TERN_DEPLOY_BEARER':token,'TERN_DEPLOY_STORE_DIR':str(store)}]:
  run('node',notes/'gateway.mjs',ok=False,env={'PATH':os.environ['PATH'],**env})
print('PASS native/Wasm exports for all 3 targets, auth + routes + SQLite restart + invalid config; browser '+('SKIPPED' if os.environ.get('TERN_DEPLOY_SKIP_BROWSER')=='1' else 'PASS'))
