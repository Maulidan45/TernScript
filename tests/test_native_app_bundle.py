#!/usr/bin/env python3
"""Standalone native embedded Wasm app, real browser and durable rollback/restore."""
import hashlib, os, pathlib, sqlite3, subprocess, tempfile
from http.client import HTTPConnection
from playwright.sync_api import sync_playwright
from todo_fixture import ROOT,CLI,BASE,fixture,running
CHROME=os.environ.get('TERN_CHROME_HEADLESS')
if not CHROME:raise SystemExit('Set TERN_CHROME_HEADLESS to trusted local Chrome headless shell')
checks=0

def check(ok,detail=None):
 global checks
 assert ok,detail
 checks+=1

def snapshot(store,root,expected):
 data=(store/'todos.terndb').read_bytes()
 assert data[:8]==b'TERNDB1\0'
 assert hashlib.sha256(data[40:]).digest()==data[8:40]
 raw=root/'inspect.sqlite';raw.write_bytes(data[40:])
 with sqlite3.connect(f'file:{raw}?mode=ro',uri=True) as db:
  assert db.execute('pragma integrity_check').fetchone()==('ok',)
  rows=db.execute('select id,title,done from todos order by id').fetchall()
 check(rows==expected,(rows,expected));return hashlib.sha256(data).hexdigest()

def http(port,method,path,headers=None,body=None):
 conn=HTTPConnection('127.0.0.1',port,timeout=4)
 try:
  conn.request(method,path,body=body,headers=headers or {});r=conn.getresponse();return r.status,dict(r.headers),r.read()
 finally:conn.close()

with tempfile.TemporaryDirectory(prefix='tern-embedded-app-') as d:
 root=pathlib.Path(d);project,port,_,store,env=fixture(root/'app')
 v1=root/'app-v1';v2=root/'app-v2';cache=root/'cache';cache.mkdir()
 def build(out):
  r=subprocess.run([CLI,'build-app',project,'-o',out],capture_output=True,text=True,timeout=120)
  check(r.returncode==0,(r.stdout,r.stderr));check(out.read_bytes().startswith(b'\x7fELF'))
 build(v1);first=v1.read_bytes();check(b'TernScript Tasks' in first)
 duplicate=root/'app-duplicate';build(duplicate);check(duplicate.read_bytes()==first)
 collision=subprocess.run([CLI,'build-app',project,'-o',v1],capture_output=True,text=True,timeout=15)
 check(collision.returncode!=0 and v1.read_bytes()==first)
 # Exact compiler contract cannot be silently replaced by stale UI data.
 contract=project/'ui/contracts.json';original=contract.read_bytes();contract.write_text('{}')
 failure=subprocess.run([CLI,'build-app',project,'-o',root/'stale'],capture_output=True,text=True,timeout=15)
 check(failure.returncode!=0 and not (root/'stale').exists());contract.write_bytes(original)
 style=project/'ui/style.css';saved_style=style.read_bytes();style.unlink();outside=root/'outside.css';outside.write_text('body{color:red}');style.symlink_to(outside)
 denied=subprocess.run([CLI,'build-app',project,'-o',root/'sym'],capture_output=True,text=True,timeout=15)
 check(denied.returncode!=0 and not (root/'sym').exists());style.unlink();style.write_bytes(saved_style)
 index=project/'ui/index.html';index.write_text(index.read_text().replace('<title>TernScript Tasks</title>','<title>TernScript Tasks V2</title>'))
 build(v2);check(v1.read_bytes()!=v2.read_bytes())
 # Runtime tests deliberately remove compiler/Node from backend PATH, while
 # the driver uses the trusted actual Chrome browser executable separately.
 appenv={**env,'TERN_ALLOW_EMBEDDED_UI':'loopback','TERN_HTTP_GRACEFUL':'1','PATH':'/nonexistent'}
 unset={k:v for k,v in appenv.items() if k!='TERN_ALLOW_EMBEDDED_UI'};denied=subprocess.run([v1],env=unset,capture_output=True,text=True,timeout=5)
 check('TERN-R0109' in denied.stderr and 'listening' not in denied.stderr,(denied.stdout,denied.stderr))
 title='Acknowledged 🌊 <b>literal</b>';extra='Second confirmed task'
 def browser_session(binary,environment,label,action):
  with running([binary],environment,root/f'{label}.log','listening'):
   with sync_playwright() as play:
    browser=play.chromium.launch(executable_path=CHROME,headless=True,chromium_sandbox=True,args=['--disable-background-networking','--disable-component-update','--disable-sync'],env={**BASE,'XDG_CACHE_HOME':str(cache)})
    try:
     page=browser.new_page(viewport={'width':1100,'height':900});errors=[];page.on('pageerror',lambda e:errors.append(str(e)))
     response=page.goto(f'http://127.0.0.1:{port}/',wait_until='load',timeout=15000)
     check(response.status==200);check("'wasm-unsafe-eval'" in response.headers['content-security-policy'])
     def ready():page.locator('#status').filter(has_text='Ready').wait_for(state='visible',timeout=10000)
     def click(id):page.locator('#'+id).click();ready()
     def text(id):return page.locator('#'+id).inner_text()
     def save(slot,value):click('slot'+str(slot));page.locator('#title_input').fill(value);click('save');check(text('loaded_title')==value)
     ready();action(page,click,text,save);check(not errors,errors)
    finally:browser.close()
   status,headers,wasm=http(port,'GET','/app.wasm');check(status==200 and headers['Content-Type']=='application/wasm' and wasm.startswith(b'\x00asm'))
   check(http(port,'GET','/server.tern')[0]==404)
   check(http(port,'GET','/../server.tern')[0]==404)
   check(http(port,'POST','/app.wasm',{'Origin':f'http://127.0.0.1:{port}','Content-Type':'application/json'},b'{}')[0]==405)
   check(http(port,'GET','/',{'Host':'evil.invalid'})[0]==403)
   check(http(port,'POST','/todo/1',{'Content-Type':'application/json'},b'{"text":"evil"}')[0]==403)
   check(http(port,'GET','/todo/3',{'Sec-Fetch-Site':'cross-site'})[0]==403)
 def write1(page,click,text,save):
  check(text('total')=='0');save(3,title);click('complete');check(text('state3')=='Complete' and text('total')=='1');check(page.locator('#loaded_title b').count()==0)
 browser_session(v1,appenv,'write1',write1)
 snapshot(store,root,[(3,title,1)])
 backup=root/'restore';backup.mkdir(mode=0o700)
 private=root/'backup';private.mkdir(mode=0o700);archive=private/'todos.terndb'
 for args in ([CLI,'db','backup','todos','--from',store,'-o',archive],[CLI,'db','restore','todos','--from',archive,'--to',backup]):
  result=subprocess.run(args,capture_output=True,text=True,timeout=15);check(result.returncode==0,(result.stdout,result.stderr))
 check(archive.read_bytes()==(store/'todos.terndb').read_bytes())
 def write2(page,click,text,save):
  check(page.title()=='TernScript Tasks V2');check(text('state3')=='Complete');click('slot3');click('load');check(text('loaded_title')==title);save(6,extra);check(text('state6')=='Pending');check(text('total')=='2')
 browser_session(v2,appenv,'write2',write2);live=snapshot(store,root,[(3,title,1),(6,extra,0)])
 def rollback(page,click,text,save):
  check(page.title()=='TernScript Tasks');check(text('total')=='2');click('slot6');click('load');check(text('loaded_title')==extra);click('slot3');click('load');check(text('loaded_title')==title)
 browser_session(v1,appenv,'rollback',rollback);check(snapshot(store,root,[(3,title,1),(6,extra,0)])==live)
 def restore(page,click,text,save):
  check(text('total')=='1');check(text('state6')=='Empty');click('slot3');click('load');check(text('loaded_title')==title)
 browser_session(v1,{**appenv,'TERN_DB_STORE_DIR':str(backup)},'restore',restore)
 snapshot(backup,root,[(3,title,1)]);check(snapshot(store,root,[(3,title,1),(6,extra,0)])==live)
print(f'PASS {checks} standalone native embedded-app browser, exact data backup/restore and executable rollback checks; local only, no Node runtime proxy.')
