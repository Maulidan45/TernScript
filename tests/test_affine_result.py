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
 ((ROOT/'tests/fixtures/affine_result/main.tern').read_text(),'Halo🌊\n42\n42\n5.5\ndiscarded\ntrue\n'),
 (prefix+'''fn pass(r:Result<Text,String>)->Result<Text,String>{return move(r)}
fn show(r:Result<Text,String>){
 match move(r){Ok(t)=>{text.print(t)}
 Err(s)=>{print(s)}}
}
fn work(){
 var r:Result<Text,String> = Ok(text.new("old"))
 r=Ok(text.new("new🌊"))
 show(pass(move(r)))
 r=Err("error")
 show(move(r))
 let t=text.new("moved")
 show(Ok(move(t)))
 show(Err("scalar"))
 let unused:Result<Text,Text> = Ok(text.new("unused"))
 assert(text.live()==1)
}
work()
assert(text.live()==0)
''','new🌊\nerror\nmoved\nscalar\n'),
 (prefix+'''fn get(r:Result<Int,Text>)->Int{
 match move(r){Ok(v)=>{return v}
 Err(t)=>{return text.chars(t)}}
}
fn take(r:Result<List<Float>,Float>)->Float{
 match move(r){Ok(v)=>{return v[0]}
 Err(e)=>{return e}}
}
fn work(){
 var r:Result<Int,Text> = Ok(0)
 for i in 1..3{
  print(get(move(r)))
  r=Ok(i)
 }
 print(get(move(r)))
 print(get(Err(text.new("🌊"))))
 print(take(Ok(collections.floats(5.5))))
 print(take(Err(2.5)))
 assert(false && get(Err(text.new("x")))==1 || get(Ok(42))==42)
}
work()
assert(text.live()==0)
assert(collections.live()==0)
''','0\n1\n2\n1\n5.5\n2.5\n'),
 (prefix+'''fn take(r:Result<Text,List<Int>>)->Text{
 match move(r){Ok(t)=>{return move(t)}
 Err(v)=>{return text.from_int(v[0])}}
}
fn show(o:Option<Text>, r:Result<Text,List<Int>>){
 match move(o){
 Some(x)=>{text.print(x)}
 None=>{print(0)}
 }
 let t=take(move(r))
 text.print(t)
}
show(Some(text.new("option")),Ok(text.new("result")))
show(None(),Err(collections.list(42)))
assert(text.live()==0)
assert(collections.live()==0)
''','option\nresult\n0\n42\n'),
]
negative=[
 ('let t=text.new("x")\nlet a=Ok(move(t))','TERN-E'),
 ('let t=text.new("x")\nlet a:Result<Text,Int> = Ok(t)','affine or borrowed'),
 ('let a:Result<Text,Int> = Err(1)\nlet b=a','affine or borrowed'),
 ('let a:Result<Text,Int> = Err(1)\nlet b=move(a)\nlet c=move(a)','moved'),
 ('let a:Result<Text,Int> = Err(1)\nmatch a {Ok(t)=>{text.print(t)}\nErr(e)=>{print(e)}}','requires match move'),
 ('let a:Result<Text,Int> = Err(1)\nborrow a as r{print(1)}','TERN-E'),
 ('let a:Result<Text,Int> = Ok(collections.list(1))','TERN-E0201'),
 ('let a:Result<Text,Int> = Err(true)','TERN-E0201'),
 ('let a:Result<Text,Int> = Some(text.new("x"))','TERN-E0201'),
 ('fn f(a:Result<Text,Option<Int>>){}','nested copyable'),
 ('fn f(a:Result<Option<Ref<Text>>,Int>){}','copyable'),
 ('fn f(a:Result<Ref<Text>,Int>){}','copyable'),
 ('struct Bad {r:Result<Text,Int>}\nprint(1)','copyable'),
 ('let a:Array<Result<Text,Int>,1> = []','TERN-E'),
 ('async fn bad(){let a:Result<Text,Int> = Err(1)}','TERN-E0220'),
 ('fn hidden(){let a:Result<Text,Int> = Err(1)\nwhile true{}}\nasync fn tasker(){hidden()}','TERN-E0220'),
 ('let a:Result<Text,Int> = Err(1)\nprint(a)','TERN-E'),
 ('let a:Result<Text,Int> = Err(1)\nif true {let b=move(a)} else {print(0)}','availability differs across control-flow join'),
 ('fn take(a:Result<Text,Int>)->Bool{return true}\nlet a:Result<Text,Int> = Err(1)\nassert(true || take(move(a)))','availability differs across control-flow join'),
 ('let a:Result<Text,Int> = Err(1)\nlet b:Result<Text,Bool> = move(a)','TERN-E0201'),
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
 (p/'helpers.tern').write_text('use std.text\npub fn create()->Result<Int,Text>{return Err(text.new("Halo"))}\npub fn count(a:Result<Int,Text>)->Int{match move(a){Ok(v)=>{return v}\nErr(t)=>{return text.chars(t)}}}\n')
 src.write_text('use std.text\nuse helpers as h\nprint(h.count(h.create()))\nassert(text.live()==0)\n')
 assert call(p,CLI,'run',src,'--profile','size')=='4\n'
 call(p,CLI,'build',src,'--target','wasm','-o',wasm);assert call(p,'node',HOST,wasm)=='4\n';executions+=2
 lib=p/'kit';lib.mkdir();(lib/'ternscript.toml').write_text('[project]\nname="kit"\nversion="1.0.0"\n');(lib/'main.tern').write_text((p/'helpers.tern').read_text())
 call(lib,CLI,'pkg','pack')
 app=p/'app';app.mkdir();(app/'ternscript.toml').write_text('[project]\nname="app"\nversion="1.0.0"\n');(app/'main.tern').write_text('use std.text\nuse kit\nprint(kit.count(kit.create()))\nassert(text.live()==0)\n')
 call(app,CLI,'pkg','install',lib/'kit-1.0.0.ternpkg')
 assert call(app,CLI,'run','--locked')=='4\n'
 call(app,CLI,'build',app/'main.tern','--target','wasm','-o',app/'app.wasm');assert call(app,'node',HOST,app/'app.wasm')=='4\n';executions+=2
print(f'PASS {checks} actual owning Result CLI operations; {executions} real native/Wasm executions.')
