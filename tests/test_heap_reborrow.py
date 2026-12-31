#!/usr/bin/env python3
"""Exercise explicit lexical reborrows and parent freezing through real ABI."""
import os,pathlib,subprocess,tempfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get('TERN_TEST_CLI',ROOT/'target/release/ternscript')).resolve()
HOST=ROOT/'targets/wasm/run.mjs';checks=0
def call(cwd,*args,ok=True,error=None):
 global checks
 r=subprocess.run(list(map(str,args)),cwd=cwd,capture_output=True,text=True,timeout=45)
 assert (r.returncode==0)==ok,(args,r.returncode,r.stdout,r.stderr)
 if error:assert error in r.stdout+r.stderr,(args,r.stdout,r.stderr)
 checks+=1
 return r.stdout
prefix='use std.text\nuse std.collections\n'
positive='''fn count(r:Ref<Text>)->Int=text.chars(r)
fn extend(r:MutRef<Text>){text.append(r,"!")}
fn decorate(r:MutRef<Text>)->Int{
 borrow r as q {
  borrow q as child {assert(count(child)==2)}
  assert(count(q)==2)
 }
 borrow mut r as child {
  extend(child)
  borrow child as q {assert(count(q)==3)}
 }
 extend(r)
 return text.chars(r)
}
fn early(r:MutRef<Text>,flag:Bool)->Int{
 borrow mut r as q {
  if flag {return text.chars(q)}
  text.append(q,"?")
 }
 return text.chars(r)
}
fn shared(a:Ref<Text>,b:Ref<Text>)->Int {
 borrow a as child {return count(child)+count(b)}
}
fn grow(r:MutRef<List<Int>>){
 for i in 0..3 {
  borrow mut r as child {collections.push(child,i)}
 }
 borrow r as child {assert(len(child)==4)}
 r[0]=42
}
fn fl(r:MutRef<List<Float>>){
 borrow mut r as a {a[0]=5.5}
}
fn flag(r:MutRef<List<Bool>>)->Bool {
 borrow mut r as v {
  v[0]=true
  borrow v as q {return q[0]}
 }
}
fn show(){
 var t=text.new("A🌊")
 borrow mut t as q {
  assert(decorate(q)==4)
  assert(early(q,true)==4)
  assert(early(q,false)==5)
  borrow q as child {assert(shared(child,child)==10)}
 }
 text.print(t)
 var xs=collections.list(0)
 borrow mut xs as q {grow(q)}
 print(xs[0]+xs[3])
 var fs=collections.floats(0.0)
 borrow mut fs as q {fl(q)}
 print(fs[0])
 var bs=collections.bools(false)
 borrow mut bs as r {assert(flag(r))}
 print(bs[0])
 assert(text.live()==1)
 assert(collections.live()==3)
}
show()
assert(text.live()==0)
assert(collections.live()==0)
'''
negative=[
 ('fn f(r:Ref<Text>){borrow mut r as q{text.append(q,"!")}}','TERN-E0206'),
 ('fn f(r:Ref<List<Int>>){borrow mut r as q{q[0]=1}}','TERN-E0206'),
 ('fn f(r:MutRef<Text>){borrow r as q{text.append(q,"!")}}','TERN-E0206'),
 ('fn f(r:MutRef<Text>){borrow r as q{text.append(r,"!")}}','TERN-E0212'),
 ('fn f(r:MutRef<Text>){borrow mut r as q{text.print(r)}}','TERN-E0212'),
 ('fn f(r:MutRef<List<Int>>){borrow mut r as q{r[0]=1}}','TERN-E0212'),
 ('fn h(r:MutRef<Text>){}\nfn f(r:MutRef<Text>){borrow mut r as q{h(r)}}','TERN-E0212'),
 ('fn h(a:MutRef<Text>,b:MutRef<Text>){}\nfn f(r:MutRef<Text>){borrow mut r as q{h(r,q)}}','TERN-E0212'),
 ('fn f(r:MutRef<Text>){borrow mut r as q{let b=q}}','TERN-E0212'),
 ('fn f(r:MutRef<Text>){borrow mut r as q{let b=move(q)}}','TERN-E'),
 ('fn f(r:MutRef<Text>){borrow mut r as q{}\nlet b=move(r)}','TERN-E'),
 ('fn f(r:MutRef<Text>){borrow mut r as q{}\ntext.print(q)}','TERN-E'),
 ('fn f(r:MutRef<Text>){borrow mut r as r{}}','TERN-E0203'),
 ('var t=text.new("x")\nborrow mut t as q {borrow mut q as r{text.append(t,"!")}}','TERN-E0212'),
 ('var t=collections.list(1)\nborrow mut t as q {borrow mut q as r{q[0]=2}}','TERN-E0212'),
 ('async fn f(r:MutRef<Text>) {borrow r as q{text.print(q)}}','TERN-E0220'),
]
with tempfile.TemporaryDirectory(prefix='tern-reborrow-') as d:
 p=pathlib.Path(d);main=p/'main.tern'; main.write_text(prefix+positive)
 for profile in ('debug','release','size'):
  expected='A🌊!!?\n44\n5.5\ntrue\n'
  assert call(p,CLI,'run',main,'--profile',profile)==expected
  exe=p/'test.wasm'
  call(p,CLI,'build',main,'--profile',profile,'--target','wasm','-o',exe)
  assert call(p,'node',HOST,exe)==expected
 for source,err in negative:
  main.write_text(prefix+source)
  for target in ('native','wasm'):
   call(p,CLI,'check',main,'--target',target,ok=False,error=err)
print(f'PASS {checks} actual heap reborrow operations: scopes, shared/exclusive, native/Wasm 3 profiles, early returns, loop, freeze/escape rejection.')
