#!/usr/bin/env python3
"""Direct native cooperative task loops always yield at a continuing backedge."""
import os,pathlib,subprocess,tempfile
ROOT=pathlib.Path(__file__).resolve().parents[1];CLI=pathlib.Path(os.environ.get('TERN_TEST_CLI',ROOT/'target/release/ternscript')).resolve();checks=0

def call(*args,ok=True,why=None):
 global checks
 r=subprocess.run(list(map(str,args)),capture_output=True,text=True,timeout=45)
 assert (r.returncode==0)==ok,(r.args,r.returncode,r.stdout,r.stderr)
 if why:assert why in r.stdout+r.stderr,(r.args,r.stdout,r.stderr)
 checks+=1;return r
with tempfile.TemporaryDirectory(prefix='tern-async-loop-') as d:
 p=pathlib.Path(d);src=p/'main.tern';exe=p/'app';(p/'ternscript.toml').write_text('[permissions]\ntask_schedule=true\n')
 def write(s):src.write_text('use std.task\n'+s)
 def run(s,profile,want=None):
  write(s);call(CLI,'build',src,'--profile',profile,'-o',exe);r=call(exe)
  if want is not None:assert r.stdout==want and not r.stderr,(s,r.stdout,r.stderr)
  return r
 def reject(s,why='TERN-E0220'):write(s);call(CLI,'check',src,ok=False,why=why)
 for prof in ('debug','release','size'):
  run('''async fn w(n:Int){var i=0
 while i<n{let x=i+1\nawait task.sleep(0)\nassert(x==i+1)\ni+=1}
 print(i)}
 print(task.run_int(w,42))''',prof,'42\n0\n')
  run('''fn bound(n:Int)->Int{print("bound")\nreturn n}
 async fn w(n:Int){var sum=0\nfor i in 0..bound(n){let before=i\nawait task.sleep(0)\nassert(before==i)\nsum+=i}\nprint(sum)}
 print(task.run_int(w,10))''',prof,'bound\n45\n0\n')
  run('''async fn w(){for i in 3..1{print(999)}\nfor j in 2..2{print(999)}\nfor k in 9223372036854775806..9223372036854775807{print(k)}\nprint(42)}
 print(task.run(w))''',prof,'9223372036854775806\n42\n0\n')
  run('''async fn w(){var sum=0\nfor i in 0..3{var j=0\nwhile j<2{if i==1{await task.sleep(0)}\nmatch Some(j){Some(v)=>{await task.sleep(0)\nsum+=i+v}\nNone=>print(999)}\nj+=1}}\nprint(sum)}\nprint(task.run(w))''',prof,'9\n0\n')
  run('''async fn w(n:Int){var sum=0\nfor i in 0..n{sum+=i}\nprint(sum)}\nprint(task.run_int(w,5,w,10))''',prof,'10\n45\n0\n')
  r=run('''async fn p(){for i in 1..11{await task.send(0,i)}\nprint("sender done")}
 async fn c(){await task.sleep(5)\nfor j in 1..11{let n=await task.recv(0)\nassert(n==j)\nprint(n)}}
 print(task.run(p,c))''',prof)
  lines=r.stdout.splitlines();assert [int(x) for x in lines if x.isdigit()]==list(range(1,11))+[0] and 'sender done' in lines and not r.stderr,r
  run('''async fn w(){for i in 0..4{if i==2{return}\nprint(i)}\nprint(999)}\nprint(task.run(w))''',prof,'0\n1\n0\n')
  r=run('''async fn busy(){var i=0\nwhile i<5000{i+=1}\nprint("busy done")}
 async fn other(){print("other")}
 print(task.run(busy,other))''',prof)
  assert r.stdout=='other\nbusy done\n0\n' and not r.stderr,r
  r=run('''async fn w(){print("start")\nwhile true{}\nprint("no")}
 print(task.run_for(20,w))''',prof)
  assert r.stdout in ('start\n75\n','start\n70\n') and ('TERN-R0403' in r.stderr if '75\n' in r.stdout else 'TERN-R0404' in r.stderr),r
  run('''async fn w(){for i in 0..1{let x=[19,23]\nawait task.sleep(0)\nprint(x[0]+x[1])}}\nprint(task.run(w))''',prof,'42\n0\n')
  # Index plus bound require two frame words; direct range scalar locals count.
  local='async fn w(){for i in 0..1{\n'+'\n'.join(f'let x{n}=42' for n in range(254))+'\nawait task.sleep(0)\nprint(x253)\n}}\nprint(task.run(w))'
  run(local,prof,'42\n0\n')
 reject(local.replace('await task.sleep(0)','let too_many=1\nawait task.sleep(0)'))
 # Single implicit head + 1023 explicit awaits is the state budget.
 sites='async fn w(){for i in 0..1{\n'+'\n'.join('await task.sleep(0)' for _ in range(1023))+'\nprint(42)\n}}\nprint(task.run(w))'
 run(sites,'size','42\n0\n');reject(sites.replace('print(42)','await task.sleep(0)\nprint(42)'))
 for bad in [
  'async fn w(){for x in [1,2]{await task.sleep(0)}}',
  'fn spin(n:Int)->Int{var i=0\nwhile i<n{i+=1}\nreturn i}\nasync fn w(){for i in 0..2{print(spin(i))}}',
  'fn spin(n:Int)->Int=spin(n)\nasync fn w(){while true{print(spin(1))}}',
  'async fn w(){var x=own(1)\nborrow x as b{while true{await task.sleep(0)}}}',
  'async fn w(){var x=own(1)\nborrow x as b{while true{print(read(b))}}}',
 ]:reject(bad)
print(f'PASS {checks} native cooperative loop build/run/check operations; while/range yields, frame bounds, deadlines, FIFO and transitive denials.')
