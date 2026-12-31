#!/usr/bin/env python3
"""Resumable native if/else branches, typed frame locals, bounded task semantics."""
import os,pathlib,subprocess,tempfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get('TERN_TEST_CLI',ROOT/'target/release/ternscript')).resolve()
checks=0

def invoke(args,ok=True,why=None):
 global checks
 r=subprocess.run(list(map(str,args)),capture_output=True,text=True,timeout=45)
 assert (r.returncode==0)==ok,(args,r.returncode,r.stdout,r.stderr)
 if why:assert why in r.stdout+r.stderr,(args,r.stdout,r.stderr)
 checks+=1
 return r

with tempfile.TemporaryDirectory(prefix='tern-async-branch-') as d:
 p=pathlib.Path(d);src=p/'main.tern';manifest=p/'ternscript.toml'
 manifest.write_text('[permissions]\ntask_schedule=true\n')
 def write(s):src.write_text('use std.task\n'+s)
 def run(s,profile,want,err=None):
  write(s);out=p/'app';invoke([CLI,'build',src,'--profile',profile,'-o',out]);r=invoke([out]);assert r.stdout==want,(r.stdout,want,r.stderr)
  assert err in r.stderr if err else not r.stderr,r.stderr
 def reject(s,why='TERN-E0220',target='native'):
  write(s);invoke([CLI,'check',src,'--target',target],False,why)
 branches='''fn choose(n:Int)->Bool{print("condition")\nreturn n>0}
async fn worker(n:Int) {
 var outer=n
 if choose(n) {
  var local=40
  let b=true
  let f=1.25
  let text="positive"
  if b {
   let inner=3
   await task.sleep(0)
   local+=inner
   assert(f==1.25)
  } else { print("unreachable") }
  print(local)
  print(text)
  outer+=local
 } else {
  var local=7
  await task.sleep(0)
  local+=1
  print(local)
  outer+=local
 }
 await task.sleep(0)
 print(outer)
}
print(task.run_int(worker,1))
print(task.run_int(worker,-1))
'''
 for profile in ('debug','release','size'):
  run(branches,profile,'condition\n43\npositive\n44\n0\ncondition\n8\n7\n0\n')
  run('''async fn receiver(n:Int){
  if n>0 {
   var c=n
   let got=await task.recv(0)
   await task.sleep(0)
   print(got+c)
  } else { print("wrong") }
 }
 async fn sender(n:Int) {
  if n>0 { await task.sleep(2)\nawait task.send(0,n) }
 }
 print(task.run_int(receiver,2,sender,40))''',profile,'42\n0\n')
  run('''async fn w(n:Int){if n>0 {let a=n\nawait task.sleep(0)\nprint(a)\nreturn}\nprint(0)}
 print(task.run_int(w,42))\nprint(task.run_int(w,0))''',profile,'42\n0\n0\n0\n')
  run('''async fn w(n:Int){if n>0 {let x=n\nprint(x)\nawait task.sleep(500)\nprint(999)}\nprint(888)}
 print(task.run_for_int(10,w,42))''',profile,'42\n75\n','TERN-R0403')
  run('''async fn w(n:Int){if true{let x=n\nawait task.sleep(0)\nprint(x)}}\nprint(task.run_int(w,19,w,23))''',profile,'19\n23\n0\n')
  run('''fn pick(n:Int)->Option<Int>{print("pick")\nif n>0{return Some(n)}\nreturn None()}
 async fn w(n:Int){match pick(n){Some(k)=>{let a=k+1\nawait task.sleep(0)\nprint(a)\nprint(k)}\nNone=>{await task.sleep(0)\nprint(0)}}}\nprint(task.run_int(w,41))\nprint(task.run_int(w,0))''',profile,'pick\n42\n41\n0\npick\n0\n0\n')
  run('''fn select(n:Int)->Result<Int,String>{if n>0{return Ok(n)}\nreturn Err("failure")}
 async fn w(n:Int){match select(n){Err(msg)=>{await task.sleep(0)\nprint(msg)}\nOk(v)=>{if v>0{await task.sleep(0)\nprint(v)}}}}\nprint(task.run_int(w,42))\nprint(task.run_int(w,0))''',profile,'42\n0\nfailure\n0\n')
  run('''async fn w(){let n=2\nmatch Some([19,23]){Some(_)=>{await task.sleep(0)\nprint(n)}\nNone=>print(0)}}\nprint(task.run(w))''',profile,'2\n0\n')
  run('''async fn w(){match Some([19,23]){Some(a)=>{await task.sleep(0)\nprint(a[0]+a[1])}\nNone=>print(0)}}\nprint(task.run(w))''',profile,'42\n0\n')
  run('''async fn w(){if true{let a=[19,23]\nawait task.sleep(0)\nprint(a[0]+a[1])}}\nprint(task.run(w))''',profile,'42\n0\n')
  # Non-suspending nested aggregate stays valid; aggregate does not cross await.
  run('''async fn w(){if true{let a=[19,23]\nprint(a[0]+a[1])}\nawait task.sleep(0)}\nprint(task.run(w))''',profile,'42\n0\n')
  locals_src='async fn w(n:Int){if n>0{\n'+'\n'.join(f'let a{i}=n' for i in range(256))+'\nawait task.sleep(0)\nprint(a255)\n}}\nprint(task.run_int(w,42))'
  run(locals_src,profile,'42\n0\n')
 reject(locals_src.replace('await task.sleep(0)','let extra=n\nawait task.sleep(0)'))
 sites='async fn w(){if true{\n'+'\n'.join('await task.sleep(0)' for _ in range(1024))+'\nprint(42)\n}}\nprint(task.run(w))'
 run(sites,'size','42\n0\n')
 reject(sites.replace('print(42)','await task.sleep(0)\nprint(42)'))
 for bad in [
  'async fn w(){for x in [1,2]{await task.sleep(0)}}',
  'async fn w(){if true{var x=own(1)\nborrow x as r{for i in 0..2{await task.sleep(0)}}}}',
  'async fn w(){var x=own(1)\nborrow x as r{match Some(1){Some(n)=>{await task.sleep(n)}\nNone=>print(0)}}}',
  'async fn w(){if true{var x=own(1)\nborrow x as r{await task.sleep(0)}}}',
  'async fn w(){if true{let x=own(19)\nawait task.sleep(0)\nprint(read(x))}}',
  'use std.db\nfn q()->Int=db.query("SELECT 1")\nasync fn w(){if true{await task.sleep(0)\nprint(q())}}',
  'async fn w(){if true{await task.sleep(0)}}\nw()',
 ]:reject(bad)
 reject('async fn w(){if true{await task.sleep(0)}}\nprint(task.run(w))','TERN-E0402','wasm')
 manifest.write_text('[permissions]\n')
 reject('async fn w(){if true{await task.sleep(0)}}\nprint(task.run(w))','TERN-E0403')
print(f'PASS {checks} actual async-branch build/run/check operations; three profiles, both branches, nested state, cancellation, typed frames, limits and fail-closed scope.')
