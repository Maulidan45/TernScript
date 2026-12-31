#!/usr/bin/env python3
"""Native affine Text/List suspension: exact typed cleanup on normal and cancelled groups."""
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
with tempfile.TemporaryDirectory(prefix='tern-owned-async-') as d:
 p=pathlib.Path(d);src=p/'main.tern';exe=p/'app';manifest=p/'ternscript.toml';manifest.write_text('[permissions]\ntask_schedule=true\n')
 def write(s):src.write_text('use std.task\nuse std.text\nuse std.collections\n'+s)
 def run(s,prof,want,err=None):
  write(s);call([CLI,'build',src,'--profile',prof,'-o',exe]);r=call([exe]);assert r.stdout==want,(s,r.stdout,want,r.stderr);assert err in r.stderr if err else not r.stderr,r.stderr
 def bad(s,why='TERN-E0220',target='native'):
  write(s);r=call([CLI,'check',src,'--target',target],False);assert why in r.stdout+r.stderr,(s,r.stdout,r.stderr)
 for prof in ('debug','release','size'):
  run('''async fn w(n:Int){var t=text.new("hello")
 var ints=collections.list(n,2)
 let floats=collections.floats(1.5,2.5)
 let flags=collections.bools(true,false)
 await task.sleep(0)
 text.append(t," world")
 collections.push(ints,3)
 assert(ints[0]==n)
 assert(floats[1]==2.5)
 assert(flags[0])
 let moved=move(t)
 t=text.new("after")
 await task.sleep(0)
 text.print(moved)
 text.print(t)
 print(ints[0]+ints[1])
}
let outer=text.new("outer")
print(task.run_int(w,40))
assert(text.live()==1)
assert(collections.live()==0)
text.print(outer)''',prof,'hello world\nafter\n42\n0\nouter\n')
  run('''async fn w(n:Int){let t=text.new("outer")
 if n==1{let inner=text.new("inner")\nlet xs=collections.list(42)\nawait task.sleep(0)\nprint(xs[0])\nreturn}
 await task.sleep(0)
 text.print(t)
}
print(task.run_int(w,1))\nprint(task.run_int(w,0))\nassert(text.live()==0)\nassert(collections.live()==0)''',prof,'42\n0\nouter\n0\n')
  run('''async fn w(){var total=0\nfor i in 0..10{let t=text.from_int(i)\nlet a=collections.list(i)\nawait task.sleep(0)\nassert(text.bytes(t)==1)\ntotal+=a[0]}\nprint(total)}\nprint(task.run(w))\nassert(text.live()==0)\nassert(collections.live()==0)''',prof,'45\n0\n')
  run('''async fn w(){let t=text.new("cancel")\nlet x=collections.bools(true)\nawait task.sleep(1000)\ntext.print(t)\nprint(x[0])}
print(task.run_for(10,w))\nassert(text.live()==0)\nassert(collections.live()==0)''',prof,'75\n','TERN-R0403')
  run('''async fn w(){let t=text.new("blocked")\nlet x=collections.floats(1.5)\nlet n=await task.recv(0)\ntext.print(t)\nprint(x[0])}
print(task.run(w))\nassert(text.live()==0)\nassert(collections.live()==0)''',prof,'76\n','TERN-R0407')
  run('''async fn w(){let t=text.new("invalid")\nlet x=collections.list(1)\nawait task.sleep(-1)\ntext.print(t)\nprint(x[0])}
print(task.run(w))\nassert(text.live()==0)\nassert(collections.live()==0)''',prof,'64\n','TERN-R0405')
  run('''fn count(r:Ref<Text>)->Int=text.chars(r)\nasync fn w(){let t=text.new("borrow")\nborrow t as r{assert(text.equals(r,"borrow"))\nassert(count(r)==6)}\nawait task.sleep(0)\ntext.print(t)}
async fn scalar(){print(42)}\nprint(task.run(w,scalar))\nassert(text.live()==0)''',prof,'42\nborrow\n0\n')
  run('''use std.json\nown struct Box {value:Text,count:Int}\nfn local_shapes()->Bool{let a=Box(value:text.new("x"),count:1)\nlet b:Option<Text> = Some(text.new("b"))\nlet c:Option<Option<Text>> = Some(Some(text.new("c")))\nlet d:Result<Text,Int> = Ok(text.new("d"))\nlet j=text.new("null")\nreturn json.valid(j)}\nasync fn w(){assert(local_shapes())\nassert(text.live()==0)\nawait task.sleep(0)\nprint(42)}\nprint(task.run(w))\nassert(text.live()==0)''',prof,'42\n0\n')
  run('''fn local()->Int{let a=collections.list(19,23)\nreturn a[0]+a[1]}\nasync fn w(){let before=local()\nassert(collections.live()==0)\nawait task.sleep(0)\nprint(before)}\nprint(task.run(w))\nassert(collections.live()==0)''',prof,'42\n0\n')
  run('''async fn w(n:Int){let t=text.from_int(n)\nlet x=collections.list(n)\nawait task.sleep(0)\nassert(text.bytes(t)>0)\nassert(x[0]==n)}
for i in 0..100{assert(task.run_int(w,i)==0)}\nprint(task.run_int('''+','.join(f'w,{i}' for i in range(64))+'))\nassert(text.live()==0)\nassert(collections.live()==0)',prof,'0\n')
 # Full ownership violations and transitive blocking remain denied.
 for s,why in (
  ('async fn w(){let t=text.new("a")\nlet u=move(t)\nawait task.sleep(0)\ntext.print(t)}','TERN-E021'),
  ('async fn w(){let t=text.new("a")\nborrow t as r{await task.sleep(0)}}','TERN-E0220'),
  ('async fn w(){let x:Option<Text> = Some(text.new("a"))\nawait task.sleep(0)}','TERN-E0220'),
  ('use std.fs\nasync fn w(){let t=fs.read_text("x")\nawait task.sleep(0)}','TERN-E0220'),
  ('use std.db\nfn b()->Int=db.query("SELECT 1")\nasync fn w(){let t=text.new("a")\nprint(b())}','TERN-E0220'),
 ):bad(s,why)
 sample='async fn w(){let t=text.new("a")\nawait task.sleep(0)\ntext.print(t)}\nprint(task.run(w))'
 bad(sample,'TERN-E0402','wasm');manifest.write_text('[permissions]\n');bad(sample,'TERN-E0403')
print(f'PASS {checks} native owned-frame operations; Text/List cleanup across normal return/cancellation/deadlock/invalid state, repeated groups and denials.')
