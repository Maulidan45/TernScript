#!/usr/bin/env python3
"""Owning Option actual CLI native/Wasm, denials, modules, package and profiles."""
import os,pathlib,subprocess,tempfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get('TERN_TEST_CLI',ROOT/'target/release/ternscript')).resolve()
HOST=ROOT/'targets/wasm/run.mjs'
checks=executions=0
def call(cwd,*args,ok=True,why=None):
 global checks
 r=subprocess.run(list(map(str,args)),cwd=cwd,capture_output=True,text=True,timeout=45)
 assert (r.returncode==0)==ok,(args,r.returncode,r.stdout,r.stderr)
 if why:assert why in r.stdout+r.stderr,(args,r.stdout,r.stderr)
 checks+=1
 return r.stdout
prefix='use std.text\nuse std.collections\n'
positive=[
 ((ROOT/'tests/fixtures/recursive_affine/main.tern').read_text(),'nested🌊\n42\nnone\ntransfer\n23\ndiscarded\n'),
 (prefix+'''fn show(v:Option<Option<Text>>){match move(v){
 Some(inner)=>{match move(inner){
  Some(t)=>{text.print(t)}
  None=>{print("some-none")}
 }}
 None=>{print("none")}
}}
fn work(){
 var a:Option<Option<Text>> = Some(Some(text.new("old")))
 a=Some(None())
 show(move(a))
 a=None()
 show(move(a))
 a=Some(Some(text.new("new")))
 show(move(a))
}
work()
assert(text.live()==0)
''','some-none\nnone\nnew\n'),
 (prefix+'''fn choose(v:Result<Option<Text>,Result<Int,List<Int>>>)->Int{
 match move(v){
  Ok(o)=>{match move(o){Some(t)=>{return text.chars(t)}
   None=>{return 0}}}
  Err(r)=>{match move(r){Ok(n)=>{return n}
   Err(l)=>{return l[0]}}}
 }
}
fn work(){
 var a:Result<Option<Text>,Result<Int,List<Int>>> = Ok(Some(text.new("🌊")))
 print(choose(move(a)))
 a=Err(Ok(7))
 print(choose(move(a)))
 a=Err(Err(collections.list(9)))
 print(choose(move(a)))
 for i in 1..4{
  a=Ok(None())
  assert(choose(move(a))==0)
 }
}
work()
assert(text.live()==0)
assert(collections.live()==0)
''','1\n7\n9\n'),
 (prefix+'''fn transfer(v:Option<Result<Text,Int>>)->Option<Result<Text,Int>>{
 return move(v)
}
fn wrap(r:Result<Text,Int>)->Option<Result<Text,Int>>{
 return Some(move(r))
}
fn work(){
 let r:Result<Text,Int> = Ok(text.new("drop"))
 let o:Option<Result<Text,Int>> = transfer(wrap(move(r)))
 match move(o){Some(_)=>{assert(text.live()==0)}
 None=>{assert(false)}}
 let a:Result<Option<Text>,Option<List<Bool>>> = Err(Some(collections.bools(true)))
 match move(a){Ok(_)=>{assert(false)}
 Err(b)=>{match move(b){Some(v)=>{print(v[0])}
 None=>{assert(false)}}}}
}
work()
assert(text.live()==0)
assert(collections.live()==0)
''','true\n'),
]
negative=[
 ('let o:Option<Option<Text>> = Some(None())\nlet b=o','affine or borrowed'),
 ('let o:Option<Option<Text>> = Some(None())\nlet b=move(o)\nlet c=move(o)','moved'),
 ('let o:Option<Option<Text>> = None()\nmatch o{Some(_)=>{print(1)}\nNone=>{print(0)}}','requires match move'),
 ('let r:Result<Text,Int> = Err(1)\nlet o:Option<Result<Text,Int>> = Some(r)','affine or borrowed'),
 ('let r:Result<Text,Bool> = Err(true)\nlet o:Option<Result<Text,Int>> = Some(move(r))','TERN-E0201'),
 ('let o:Option<Result<Text,Int>> = Some(Ok(collections.list(1)))','TERN-E0201'),
 ('let o:Option<Option<Text>> = Some(Err(1))','TERN-E0201'),
 ('let o:Option<Option<Text>> = Some(None())\nmatch move(o){Some(a)=>{let x=move(a)\nlet y=move(a)}\nNone=>{print(0)}}','moved'),
 ('fn f(a:Option<Option<Ref<Text>>>){}','copyable'),
 ('fn f(a:Result<Text,Option<Int>>){}','nested copyable'),
 ('struct Bad {r:Option<Option<Text>>}\nprint(1)','copyable'),
 ('let a:Array<Option<Option<Text>>,1> = []','TERN-E'),
 ('async fn bad(){let a:Option<Option<Text>> = Some(None())}','TERN-E0220'),
 ('fn hidden(){let a:Option<Option<Text>> = None()\nwhile true{}}\nasync fn tasker(){hidden()}','TERN-E0220'),
 ('let a:Option<Option<Text>>=None()\nif true {let b=move(a)} else {print(0)}','TERN-E'),
 ('fn f(a:Option<Option<Option<Option<Option<Option<Option<Option<Text>>>>>>>>){}','bounded shape'),
]
with tempfile.TemporaryDirectory(prefix='tern-result-cli-') as temp:
 p=pathlib.Path(temp);src=p/'main.tern';wasm=p/'program.wasm'
 for source,want in positive:
  src.write_text(source)
  for profile in ('debug','release','size'):
   assert call(p,CLI,'run',src,'--profile',profile)==want
   executions+=1
   call(p,CLI,'build',src,'--target','wasm','--profile',profile,'-o',wasm)
   assert call(p,'node',HOST,wasm)==want
   executions+=1
 for source,why in negative:
  src.write_text(prefix+source)
  for target in ('native','wasm'):call(p,CLI,'check',src,'--target',target,ok=False,why=why)
 (p/'helpers.tern').write_text('use std.text\npub fn create()->Option<Result<Text,Int>>{return Some(Ok(text.new("Halo")))}\npub fn count(a:Option<Result<Text,Int>>)->Int{match move(a){Some(r)=>{match move(r){Ok(t)=>{return text.chars(t)}\nErr(v)=>{return v}}}\nNone=>{return 0}}}\n')
 src.write_text('use std.text\nuse helpers as h\nprint(h.count(h.create()))\nassert(text.live()==0)\n')
 assert call(p,CLI,'run',src,'--profile','size')=='4\n'
 call(p,CLI,'build',src,'--target','wasm','-o',wasm);assert call(p,'node',HOST,wasm)=='4\n';executions+=2
 lib=p/'kit';lib.mkdir();(lib/'ternscript.toml').write_text('[project]\nname="kit"\nversion="1.0.0"\n');(lib/'main.tern').write_text((p/'helpers.tern').read_text())
 call(lib,CLI,'pkg','pack')
 app=p/'app';app.mkdir();(app/'ternscript.toml').write_text('[project]\nname="app"\nversion="1.0.0"\n');(app/'main.tern').write_text('use std.text\nuse kit\nprint(kit.count(kit.create()))\nassert(text.live()==0)\n')
 call(app,CLI,'pkg','install',lib/'kit-1.0.0.ternpkg')
 assert call(app,CLI,'run','--locked')=='4\n'
 call(app,CLI,'build',app/'main.tern','--target','wasm','-o',app/'app.wasm');assert call(app,'node',HOST,app/'app.wasm')=='4\n';executions+=2
print(f'PASS {checks} recursive owning CLI operations; {executions} real native/Wasm executions.')
