#!/usr/bin/env python3
"""Bounded copyable async frames: actual LLVM binaries, cancellation and limits."""
import os,pathlib,subprocess,tempfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get('TERN_TEST_CLI',ROOT/'target/release/ternscript')).resolve()
checks=0

def invoke(args,ok=True):
 global checks
 r=subprocess.run(list(map(str,args)),capture_output=True,text=True,timeout=45)
 assert (r.returncode==0)==ok,(args,r.returncode,r.stdout,r.stderr)
 checks+=1
 return r

with tempfile.TemporaryDirectory(prefix='tern-async-frame-') as d:
 p=pathlib.Path(d);src=p/'main.tern';out=p/'app';manifest=p/'ternscript.toml'
 manifest.write_text('[permissions]\ntask_schedule=true\n')
 def write(s):src.write_text('use std.task\n'+s)
 def run(s,profile,want,err=None):
  write(s);invoke([CLI,'build',src,'--profile',profile,'-o',out]);r=invoke([out]);assert r.stdout==want,(r.stdout,want,r.stderr)
  assert err in r.stderr if err else not r.stderr,r.stderr
 def reject(s,why='TERN-E0220',target='native'):
  write(s);r=invoke([CLI,'check',src,'--target',target],False);assert why in r.stdout+r.stderr,(s,r.stdout,r.stderr)
 for profile in ('debug','release','size'):
  run('''struct Packet {values:Array<Int,2>, label:String, on:Bool, f:Float}
async fn w(n:Int){
 var x=Packet(values:[n,2],label:"ok",on:true,f:2.5)
 let a=[n,2]
 let optional:Option<Array<Int,2>> = Some(a)
 let response:Result<Packet,Int> = Ok(x)
 await task.sleep(0)
 x.values[1]=3
 assert(x.values[0]==n)
 assert(x.values[1]==3)
 assert(x.f==2.5)
 assert(x.on)
 print(x.label)
 match optional {Some(row)=>{await task.sleep(0)\nprint(row[0]+row[1])}\nNone=>print(-1)}
 match response {Ok(saved)=>{await task.sleep(0)\nassert(saved.values[1]==2)\nprint(saved.values[0]+saved.values[1])}\nErr(e)=>print(e)}
}
print(task.run_int(w,40))''',profile,'ok\n42\n42\n0\n')
  run('''async fn w(n:Int){
 let data=Some([Some(n),None()])
 await task.sleep(0)
 match data {Some(items)=>{match items[0]{Some(v)=>{await task.sleep(0)\nassert(v==n)}\nNone=>assert(false)}\nmatch items[1]{Some(v)=>assert(false)\nNone=>print(n)}}\nNone=>assert(false)}
}
print(task.run_int(w,21,w,35))''',profile,'21\n35\n0\n')
  run('''async fn sender(){await task.sleep(2)\nawait task.send(0,23)}
async fn receiver(){let pair=[19,2]\nlet got=await task.recv(0)\nprint(pair[0]+got)}
print(task.run(receiver,sender))''',profile,'42\n0\n')
  run('''async fn w(){var row=[1,2]\nfor i in 0..4 {let pair=[i,3]\nawait task.sleep(0)\nrow[0]=row[0]+pair[0]\nrow[1]=row[1]+pair[1]}\nprint(row[0]+row[1])}
print(task.run(w))''',profile,'21\n0\n')
  run('''async fn w(){let empty:Array<Int,0> = []\nlet x=[19,23]\nawait task.sleep(0)\nassert(len(empty)==0)\nprint(x[0]+x[1])}\nprint(task.run(w))''',profile,'42\n0\n')
  run('''async fn w(){let data=[19,23]\nprint(data[0])\nawait task.sleep(1000)\nprint(data[1])}\nprint(task.run_for(10,w))\nprint(task.run(w))''',profile,'19\n75\n19\n23\n0\n','TERN-R0403')
  # 256 conservative 8-byte words, irrespective of actual element layout.
  values=','.join(str(i) for i in range(256))
  exact=f'async fn w(){{let a=[{values}]\nawait task.sleep(0)\nprint(a[255])}}\nprint(task.run(w))'
  run(exact,profile,'255\n0\n')
  reject(exact.replace(f'[{values}]',f'[{values},256]'),'too many persistent task locals')
  reject(exact.replace('await task.sleep(0)','let b=1\nawait task.sleep(0)'),'too many persistent task locals')
  reject(exact.replace(f'[{values}]',f'Some([{values}])').replace('print(a[255])','match a{Some(x)=>print(x[0])\nNone=>print(0)}'),'too many persistent task locals')
  # Aggregate match payload with zero expression uses still reserves its layout.
  run('''fn f()->Option<Array<Int,2>> = Some([19,23])\nasync fn w(){match f(){Some(unused)=>{await task.sleep(0)\nprint(42)}\nNone=>print(0)}}\nprint(task.run(w))''',profile,'42\n0\n')
 for bad in (
  'async fn w(){let x=own(1)\nawait task.sleep(0)\nprint(read(x))}',
  'async fn w(){var x=own(1)\nborrow x as b{await task.sleep(0)}}',
  'use std.text\nasync fn w(){let x:Option<Text> = Some(text.new("hi"))\nawait task.sleep(0)}',
  'use std.db\nasync fn w(){let x=1\nawait task.sleep(0)\nprint(db.query("SELECT 1"))}',
  'async fn w(){for x in [1,2]{await task.sleep(0)}}',
 ):reject(bad)
 reject('async fn w(){let a=[19,23]\nawait task.sleep(0)\nprint(a[0]+a[1])}\nprint(task.run(w))','TERN-E0402','wasm')
 manifest.write_text('[permissions]\n')
 reject('async fn w(){let a=[19,23]\nawait task.sleep(0)\nprint(a[0]+a[1])}\nprint(task.run(w))','TERN-E0403')
print(f'PASS {checks} aggregate async frame build/run/check operations; three profiles; copy semantics, cancellation, word bound, denied nested owners/loans/IO.')
