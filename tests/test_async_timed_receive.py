#!/usr/bin/env python3
"""Native typed recv_for: bounded timeout, FIFO, full Int64 and cancellation."""
import os,pathlib,subprocess,tempfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get('TERN_TEST_CLI',ROOT/'target/release/ternscript')).resolve()
checks=0

def call(args,ok=True):
 global checks
 r=subprocess.run(list(map(str,args)),capture_output=True,text=True,timeout=45)
 assert (r.returncode==0)==ok,(args,r.returncode,r.stdout,r.stderr)
 checks+=1
 return r
with tempfile.TemporaryDirectory(prefix='tern-recv-for-') as d:
 p=pathlib.Path(d);src=p/'main.tern';out=p/'app';manifest=p/'ternscript.toml'
 manifest.write_text('[permissions]\ntask_schedule=true\n')
 def write(s):src.write_text('use std.task\n'+s)
 def run(s,prof,want,err=None):
  write(s);call([CLI,'build',src,'--profile',prof,'-o',out]);r=call([out]);assert r.stdout==want,(s,r.stdout,want,r.stderr)
  assert err in r.stderr if err else not r.stderr,r.stderr
 def bad(s,why='TERN-E0220',target='native'):
  write(s);r=call([CLI,'check',src,'--target',target],False);assert why in r.stdout+r.stderr,(s,r.stdout,r.stderr)
 for prof in ('debug','release','size'):
  run('''async fn w(){
 let got:Option<Int> = await task.recv_for(0,0)
 await task.sleep(0)
 match got {Some(n)=>assert(false)\nNone=>print("empty")}
 let later=await task.recv_for(0,1)
 match later {Some(n)=>assert(false)\nNone=>print("timeout")}
}
print(task.run(w))''',prof,'empty\ntimeout\n0\n')
  run('''async fn sender(n:Int){await task.send(0,n)}
async fn receiver(n:Int){let got=await task.recv_for(0,0)
 await task.sleep(0)
 match got {Some(v)=>{assert(v==n)\nprint(v)}\nNone=>assert(false)}
}
print(task.run_int(sender,-9223372036854775807-1,receiver,-9223372036854775807-1))
print(task.run_int(sender,9223372036854775807,receiver,9223372036854775807))
print(task.run_int(sender,0,receiver,0))''',prof,'-9223372036854775808\n0\n9223372036854775807\n0\n0\n0\n')
  run('''async fn receiver(){let first=await task.recv_for(0,10)
 match first {Some(v)=>assert(false)\nNone=>print("expired")}
 let next=await task.recv_for(0,2000)
 match next {Some(v)=>print(v)\nNone=>assert(false)}
}
async fn sender(){await task.sleep(100)\nawait task.send(0,42)}
print(task.run_for(3000,receiver,sender))''',prof,'expired\n42\n0\n')
  run('''async fn plain(){let v=await task.recv(0)\nassert(v==1)}
async fn timed(){let r=await task.recv_for(0,2000)\nmatch r{Some(v)=>{assert(v==2)\nprint(v)}\nNone=>assert(false)}}
async fn sender(){await task.send(0,1)\nawait task.send(0,2)}
print(task.run(plain,timed,sender))''',prof,'2\n0\n')
  run('''async fn w(){let r=await task.recv_for(0,60000)\nmatch r{Some(v)=>print(v)\nNone=>print(999)}}
print(task.run_for(10,w))''',prof,'75\n','TERN-R0403')
  run('''async fn w(){let r=await task.recv_for(0,-1)\nprint(999)}\nprint(task.run(w))''',prof,'64\n','TERN-R0405')
  run('''async fn w(){let r=await task.recv_for(0,60001)\nprint(999)}\nprint(task.run(w))''',prof,'64\n','TERN-R0405')
  run('''async fn w(){let r=await task.recv_for(16,0)\nprint(999)}\nprint(task.run(w))''',prof,'64\n','TERN-R0406')
  run('''async fn p(){for i in 0..10{await task.send(0,i)}}
async fn c(){for i in 0..10{let got=await task.recv_for(0,2000)\nmatch got{Some(v)=>assert(v==i)\nNone=>assert(false)}}\nprint(42)}\nprint(task.run(p,c))''',prof,'42\n0\n')
  run('''async fn w(){let r=await task.recv_for(0,1)\nmatch r{Some(v)=>assert(false)\nNone=>assert(true)}}\nprint(task.run('''+','.join('w' for _ in range(64))+'))',prof,'0\n')
 for s,why in (
  ('let x=task.recv_for(0,1)','TERN-E0220'),
  ('async fn w(){await task.recv_for(0,1)}','TERN-E0220'),
  ('async fn w(){let x=await task.recv_for(0)}','TERN-E0220'),
  ('async fn w(){let x=await task.recv_for(0,true)}','TERN-E0201'),
  ('async fn w(){let x:Int=await task.recv_for(0,1)}','TERN-E0201'),
  ('async fn w(){var x=own(1)\nborrow x as b{let a=await task.recv_for(0,1)}}','TERN-E0220'),
 ):bad(s,why)
 sample='async fn w(){let r=await task.recv_for(0,1)\nmatch r{Some(v)=>print(v)\nNone=>print(0)}}\nprint(task.run(w))'
 bad(sample,'TERN-E0402','wasm')
 manifest.write_text('[permissions]\n');bad(sample,'TERN-E0403')
print(f'PASS {checks} typed timed receive native build/run/check operations; three profiles, FIFO/timeout/cancellation, limits and no sentinel.')
