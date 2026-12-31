#!/usr/bin/env python3
"""Bounded send_for: backpressure, timeout, FIFO and cancellation with Bool result."""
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
with tempfile.TemporaryDirectory(prefix='tern-send-for-') as d:
 p=pathlib.Path(d);src=p/'main.tern';exe=p/'app';manifest=p/'ternscript.toml'
 manifest.write_text('[permissions]\ntask_schedule=true\n')
 def write(s):src.write_text('use std.task\n'+s)
 def run(s,prof,want,err=None):
  write(s);call([CLI,'build',src,'--profile',prof,'-o',exe]);r=call([exe]);assert r.stdout==want,(s,r.stdout,want,r.stderr);assert err in r.stderr if err else not r.stderr,r.stderr
 def bad(s,why='TERN-E0220',target='native'):
  write(s);r=call([CLI,'check',src,'--target',target],False);assert why in r.stdout+r.stderr,(s,r.stdout,r.stderr)
 for prof in ('debug','release','size'):
  run('''async fn sender(n:Int){let sent:Bool=await task.send_for(0,n,0)\nawait task.sleep(0)\nassert(sent)}
async fn receiver(n:Int){let got=await task.recv_for(0,1000)\nmatch got{Some(v)=>{assert(v==n)\nprint(v)}\nNone=>assert(false)}}
print(task.run_int(sender,-9223372036854775807-1,receiver,-9223372036854775807-1))
print(task.run_int(receiver,9223372036854775807,sender,9223372036854775807))
print(task.run_int(sender,0,receiver,0))''',prof,'-9223372036854775808\n0\n9223372036854775807\n0\n0\n0\n')
  # Fill channel, then zero and timed send both must fail and not leak 999.
  run('''async fn sender(){for i in 0..8{await task.send(0,i)}
 let instant=await task.send_for(0,999,0)\nprint(instant)
 let late=await task.send_for(0,999,10)\nprint(late)}
async fn receiver(){await task.sleep(100)\nfor i in 0..8{let n=await task.recv(0)\nassert(n==i)}
 let r=await task.recv_for(0,0)\nmatch r{Some(v)=>assert(false)\nNone=>print("empty")}}
print(task.run_for(3000,sender,receiver))''',prof,'false\nfalse\nempty\n0\n')
  # Freed buffer slot admits oldest queued sender, preserving all payloads.
  run('''async fn sender(){for i in 0..8{await task.send(0,i)}
 let ok=await task.send_for(0,8,2000)\nassert(ok)\nawait task.send(0,9)}
async fn receiver(){await task.sleep(20)\nfor i in 0..10{let r=await task.recv_for(0,2000)\nmatch r{Some(n)=>assert(n==i)\nNone=>assert(false)}}\nprint(42)}
print(task.run_for(3000,sender,receiver))''',prof,'42\n0\n')
  run('''async fn w(){for i in 0..8{await task.send(0,i)}\nlet ok=await task.send_for(0,99,60000)\nprint(ok)}\nprint(task.run_for(20,w))''',prof,'75\n','TERN-R0403')
  run('''async fn w(){let ok=await task.send_for(0,42,-1)\nprint(ok)}\nprint(task.run(w))''',prof,'64\n','TERN-R0405')
  run('''async fn w(){let ok=await task.send_for(0,42,60001)\nprint(ok)}\nprint(task.run(w))''',prof,'64\n','TERN-R0405')
  run('''async fn w(){let ok=await task.send_for(16,42,0)\nprint(ok)}\nprint(task.run(w))''',prof,'64\n','TERN-R0406')
  run('''async fn producer(){for i in 0..20{let sent=await task.send_for(0,i,1000)\nassert(sent)}}
async fn consumer(){for i in 0..20{let got=await task.recv_for(0,1000)\nmatch got{Some(n)=>assert(n==i)\nNone=>assert(false)}}}
for g in 0..30{assert(task.run(producer,consumer)==0)}\nprint(42)''',prof,'42\n')
 for s,why in (
  ('let x=task.send_for(0,1,2)','TERN-E0220'),
  ('async fn w(){await task.send_for(0,1,2)}','TERN-E0220'),
  ('async fn w(){let x=await task.send_for(0,1)}','TERN-E0220'),
  ('async fn w(){let x=await task.send_for(0,true,1)}','TERN-E0201'),
  ('async fn w(){let x:Int=await task.send_for(0,1,2)}','TERN-E0201'),
  ('async fn w(){var x=own(1)\nborrow x as b{let a=await task.send_for(0,1,2)}}','TERN-E0220'),
 ):bad(s,why)
 sample='async fn w(){let ok=await task.send_for(0,42,0)\nprint(ok)}\nprint(task.run(w))'
 bad(sample,'TERN-E0402','wasm');manifest.write_text('[permissions]\n');bad(sample,'TERN-E0403')
print(f'PASS {checks} timed send native operations, backpressure/FIFO/timeout/zero/cancel, exact Int64, three profiles.')
