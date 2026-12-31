#!/usr/bin/env python3
"""Nonescaping explicit synchronous heap-loan helpers, native and Wasm."""
import os,pathlib,subprocess,tempfile
ROOT=pathlib.Path(__file__).resolve().parents[1];CLI=pathlib.Path(os.environ.get('TERN_TEST_CLI',ROOT/'target/release/ternscript')).resolve();HOST=ROOT/'targets/wasm/run.mjs';checks=0

def call(cwd,*args,ok=True,why=None):
 global checks
 r=subprocess.run(list(map(str,args)),cwd=cwd,capture_output=True,text=True,timeout=45)
 assert (r.returncode==0)==ok,(args,r.returncode,r.stdout,r.stderr)
 if why:assert why in r.stdout+r.stderr,(args,r.stdout,r.stderr)
 checks+=1;return r.stdout
with tempfile.TemporaryDirectory(prefix='tern-heap-loan-param-') as d:
 p=pathlib.Path(d);main=p/'main.tern'
 def write(source):main.write_text(source,encoding='utf8')
 def run(source,prof,want):
  write(source)
  assert call(p,CLI,'run',main,'--profile',prof)==want
  wasm=p/'a.wasm';call(p,CLI,'build',main,'--target','wasm','--profile',prof,'-o',wasm)
  assert call(p,'node',HOST,wasm)==want
 text_src='''use std.text
fn count(r:Ref<Text>)->Int=text.chars(r)
fn same(a:Ref<Text>,b:Ref<Text>)->Int=count(a)+count(b)
fn change(r:MutRef<Text>){text.append(r,"🌊")}
fn forward(r:MutRef<Text>){change(r)\ntext.append(r,"!")}
fn cloned(r:Ref<Text>)->Text=text.clone(r)
fn show(){
 var message=text.new("Halo")
 borrow message as q { print(same(q,q))\nlet copy=cloned(q)\ntext.print(copy) }
 borrow mut message as q { forward(q) }
 text.print(message)
 assert(text.live()==1)
}
show()
assert(text.live()==0)
'''
 list_src='''use std.collections
fn grow(r:MutRef<List<Int>>){r[0]=19\ncollections.push(r,23)}
fn pass(r:MutRef<List<Int>>){grow(r)}
fn total(r:Ref<List<Int>>)->Int=r[0]+r[1]
fn two(a:MutRef<List<Int>>,b:MutRef<List<Int>>){a[0]=19\nb[0]=23}
fn fl(r:MutRef<List<Float>>){r[0]=5.5}
fn br(r:Ref<List<Bool>>)->Bool=r[0]
fn show(){
 var a:List<Int> = collections.list(1)
 var b:List<Int> = collections.list(2)
 borrow mut a as x {borrow mut b as y {two(x,y)}}
 borrow mut a as x {pass(x)}
 borrow a as x {print(total(x))}
 print(b[0])
 var fs:List<Float> = collections.floats(1.0)
 borrow mut fs as f {fl(f)}
 print(fs[0])
 let bs:List<Bool> = collections.bools(true)
 borrow bs as z {print(br(z))}
 assert(collections.live()==4)
}
show()
assert(collections.live()==0)
'''
 for prof in ('debug','release','size'):
  run(text_src,prof,'8\nHalo\nHalo🌊!\n')
  run(list_src,prof,'42\n23\n5.5\ntrue\n')
  run('struct Ref {v:Int}\nlet x:Ref=Ref(v:42)\nprint(x.v)',prof,'42\n')
 (p/'helpers.tern').write_text('use std.text\npub fn decorate(r:MutRef<Text>)->Unit{text.append(r,"🌊")}\npub fn count(r:Ref<Text>)->Int=text.chars(r)\n')
 run('use std.text\nuse helpers as h\nvar message=text.new("A")\nborrow mut message as r{h.decorate(r)}\nborrow message as r{print(h.count(r))}\ntext.print(message)','size','2\nA🌊\n')
 # Same source emits deterministic native/Wasm outputs.
 for name in ('one','two'):call(p,CLI,'build',main,'--profile','size','-o',p/name)
 assert (p/'one').read_bytes()==(p/'two').read_bytes()
 prefix='use std.text\nuse std.collections\n'
 negative=[
 ('fn f(r:Ref<Text>){text.append(r,"!")}', 'TERN-E0206'),
 ('fn f(r:Ref<List<Int>>){r[0]=2}', 'TERN-E0206'),
 ('fn f(r:MutRef<Text>){text.append(r,"!")}\nvar a=text.new("a")\nborrow a as r{f(r)}','TERN-E0201'),
 ('fn f(r:Ref<Text>)->Int=text.chars(r)\nlet a=text.new("a")\nprint(f(a))','TERN-E0201'),
 ('fn f(r:Ref<Text>)->Ref<Text>=r','TERN-E'),
 ('fn f(r:Ref<Text>){let x=r}','TERN-E0212'),
 ('fn f(r:MutRef<Text>){let x=move(r)}','TERN-E'),
 ('fn f(r:Ref<Text>){borrow mut r as a{text.append(a,"q")}}','TERN-E'),
 ('fn f(r:MutRef<Text>,s:MutRef<Text>){text.append(r,"a")}\nvar t=text.new("a")\nborrow mut t as r{f(r,r)}','the same exclusive loan cannot be passed twice'),
 ('fn f(r:MutRef<List<Int>>,s:MutRef<List<Int>>){r[0]=1}\nvar t:List<Int> = collections.list(1)\nborrow mut t as r{f(r,r)}','the same exclusive loan cannot be passed twice'),
 ('fn f(r:MutRef<Text>,s:MutRef<Text>){}\nfn g(r:MutRef<Text>){f(r,r)}','the same exclusive loan cannot be passed twice'),
 ('fn f(x){}\nlet t=text.new("x")\nborrow t as r{f(r)}', 'explicit synchronous borrowed parameter'),
 ('fn f(r:Ref<Text>)->Int=text.chars(r)\nlet t=text.new("x")\nborrow t as r{print(f(r))}\nprint(f(r))','TERN-E'),
 ('fn f(r:Ref<Text>)->Int=text.chars(r)\nlet t=text.new("x")\nborrow t as r{print(f(t))}','TERN-E'),
 ('fn f(r:Ref<Owned<Int>>){}','TERN-E0200'),
 ('fn f(r:Ref<Ref<Text>>){}','TERN-E0200'),
 ('struct Bad {r:Ref<Text>}\nprint(1)','TERN-E'),
 ('fn f(r:Option<Ref<Text>>){}','TERN-E'),
 ('fn f(r:Ref<Text>){var other:Ref<Text> = r}','TERN-E'),
 ('async fn f(r:Ref<Text>){}','TERN-E0220'),
 ('use std.task\nfn f(r:Ref<Text>)->Int=text.chars(r)\nasync fn tasker(){let t=text.new("a")\nborrow t as r{await task.sleep(0)\nprint(f(r))}}','TERN-E0220'),
 ]
 for source,why in negative:
  # Separate the generic closing '>' and '=' in the explicit return-loan case.
  write(prefix+source.replace('->Ref<Text>=r','->Ref<Text> = r'))
  for target in ('native','wasm'):call(p,CLI,'check',main,'--target',target,ok=False,why=why)
 # Locked package borrowed helper: no new external capability; exact source snapshot.
 lib=p/'lib';lib.mkdir();(lib/'ternscript.toml').write_text('[project]\nname="kit"\nversion="1.0.0"\n');(lib/'main.tern').write_text('use std.text\npub fn count(r:Ref<Text>)->Int=text.chars(r)\n')
 call(lib,CLI,'pkg','pack');app=p/'app';app.mkdir();(app/'ternscript.toml').write_text('[project]\nname="app"\nversion="1.0.0"\n');a=app/'main.tern';a.write_text('use std.text\nuse kit\nlet t=text.new("Halo")\nborrow t as r{print(kit.count(r))}\n')
 call(app,CLI,'pkg','install',lib/'kit-1.0.0.ternpkg');assert call(app,CLI,'run','--locked')=='4\n';call(app,CLI,'build',a,'--target','wasm','-o',app/'app.wasm');assert call(app,'node',HOST,app/'app.wasm')=='4\n'
print(f'PASS {checks} actual heap loan parameter operations: native/Wasm, three profiles, exact ownership/alias/escape denials, module and locked package.')
