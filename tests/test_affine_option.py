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
 ((ROOT/'tests/fixtures/affine_option/main.tern').read_text(),'Halo🌊\nnone\ndropped\n42\n5.5\ntrue\n'),
 (prefix+'''fn pass(o:Option<Text>)->Option<Text>{return move(o)}
fn take(o:Option<Text>)->Int{
 match move(o){
  Some(t)=>{return text.chars(t)}
  None=>{return 0}
 }
}
fn work(){
 var item:Option<Text> = Some(text.new("old"))
 item=Some(text.new("new🌊"))
 print(take(pass(move(item))))
 item=None()
 print(take(move(item)))
 print(take(Some(text.new("a"))))
 print(take(None()))
}
work()
assert(text.live()==0)
''','4\n0\n1\n0\n'),
 (prefix+'''fn consume(o:Option<List<Int>>)->Int{
 match move(o){
  Some(v)=>{return v[0]}
  None=>{return 0}
 }
}
fn work(){
 var item:Option<List<Int>> = None()
 for i in 1..3{
  item=Some(collections.list(i))
  print(consume(move(item)))
  item=None()
 }
 let a:Option<List<Int>> = Some(collections.list(41))
 assert(false && consume(None())==1 || consume(Some(collections.list(41)))==41)
 assert(consume(move(a))==41)
}
work()
assert(collections.live()==0)
''','1\n2\n'),
]
negative=[
 ('let a:Option<Text> = None()\nif true {let moved=move(a)} else {print(0)}','availability differs across control-flow join'),
 ('fn take(o:Option<Text>)->Bool{return true}\nlet a:Option<Text> = None()\nassert(true || take(move(a)))','availability differs across control-flow join'),
 ('let t=text.new("x")\nlet a=Some(move(t))','TERN-E'),
 ('let t=text.new("x")\nlet a:Option<Text> = Some(t)','affine or borrowed'),
 ('let a:Option<Text> = Some(text.new("x"))\nlet b=a','affine or borrowed'),
 ('let a:Option<Text> = None()\nlet b=move(a)\nlet c=move(a)','moved'),
 ('let a:Option<Text> = None()\nmatch a {Some(t)=>{text.print(t)}\nNone=>{print(0)}}','requires match move'),
 ('let a:Option<Text> = None()\nborrow a as b{print(1)}','TERN-E'),
 ('let a:Option<Text> = Some(collections.list(1))','TERN-E0201'),
 ('let a:Option<List<Int>> = Some(text.new("x"))','TERN-E0201'),
 ('let a:Array<Option<Text>,1> = []','TERN-E'),
 ('struct Bad {t:Option<Text>}\nprint(1)','copyable'),
 ('fn f(a:Result<Text,Option<Int>>){}','nested copyable'),
 ('fn f(a:Option<Option<Ref<Text>>>){}','copyable'),
 ('async fn bad(){let a:Option<Text> = None()}','TERN-E0220'),
 ('fn hidden(){let a:Option<Text> = None()\nwhile true{}}\nasync fn tasker(){hidden()}','TERN-E0220'),
 ('let a:Option<Text> = None()\nprint(a)','TERN-E'),
]

with tempfile.TemporaryDirectory(prefix='tern-option-cli-') as temp:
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
 (p/'helpers.tern').write_text('use std.text\npub fn create()->Option<Text>{return Some(text.new("Halo"))}\npub fn count(a:Option<Text>)->Int{match move(a){Some(v)=>{return text.chars(v)}\nNone=>{return 0}}}\n')
 src.write_text('use std.text\nuse helpers as h\nprint(h.count(h.create()))\nassert(text.live()==0)\n')
 assert call(p,CLI,'run',src,'--profile','size')=='4\n'
 call(p,CLI,'build',src,'--target','wasm','-o',wasm);assert call(p,'node',HOST,wasm)=='4\n';executions+=2
 lib=p/'kit';lib.mkdir();(lib/'ternscript.toml').write_text('[project]\nname="kit"\nversion="1.0.0"\n');(lib/'main.tern').write_text((p/'helpers.tern').read_text())
 call(lib,CLI,'pkg','pack')
 app=p/'app';app.mkdir();(app/'ternscript.toml').write_text('[project]\nname="app"\nversion="1.0.0"\n');(app/'main.tern').write_text('use std.text\nuse kit\nprint(kit.count(kit.create()))\nassert(text.live()==0)\n')
 call(app,CLI,'pkg','install',lib/'kit-1.0.0.ternpkg')
 assert call(app,CLI,'run','--locked')=='4\n'
 call(app,CLI,'build',app/'main.tern','--target','wasm','-o',app/'app.wasm');assert call(app,'node',HOST,app/'app.wasm')=='4\n';executions+=2
print(f'PASS {checks} actual owning Option CLI operations; {executions} real native/Wasm executions.')
