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
 ((ROOT/'tests/fixtures/owning_record/main.tern').read_text(),'Halo🌊\n42\n5\n42\n'),
 ((ROOT/'tests/fixtures/owning_record_nested/main.tern').read_text(),'first\ntrue\nnested record\nsecond\nfalse\n42\nfirst\n'),
 (prefix+'''own struct Box { value:Text, count:Int }
fn make(n:Int)->Box{return Box(count:n,value:text.from_int(n))}
fn consume(v:Box)->Int{
 let {value:_,count}=move(v)
 return count
}
fn work(){
 var x=make(1)
 x=make(2)
 print(consume(move(x)))
 for i in 1..4{
  x=make(i)
  assert(consume(move(x))==i)
 }
 let unused=make(9)
 assert(text.live()==1)
}
work()
assert(text.live()==0)
''','2\n'),
 (prefix+'''own struct Data { left:Option<List<Int>>, right:Result<Text,Bool> }
fn pass(v:Data)->Data{return move(v)}
fn work(){
 let d=Data(left:Some(collections.list(19,23)),right:Ok(text.new("drop")))
 let {right:_,left:o}=move(d)
 match move(o){Some(v)=>{print(v[0]+v[1])}
 None=>{assert(false)}}
 let d2=pass(Data(left:None(),right:Err(true)))
 let {left:_,right:r}=move(d2)
 match move(r){Ok(t)=>{text.print(t)}
 Err(flag)=>{print(flag)}}
}
work()
assert(text.live()==0)
assert(collections.live()==0)
''','42\ntrue\n'),
]
decl='own struct Box { value:Text, count:Int }\n'
create='let a=Box(value:text.new("x"),count:1)\n'
negative=[
 ('own struct Bad {v:Int}','TERN-E0200'),
 ('own struct Bad {v:Ref<Text>}','TERN-E0200'),
 ('own struct Bad {v:Array<Int,2>}','TERN-E0200'),
 ('own struct Bad {v:Bad}','TERN-E0200'),
 ('struct Bad {v:Text}','TERN-E0200'),
 (decl+create+'let b=a','affine or borrowed'),
 (decl+create+'let b=move(a)\nlet c=move(a)','moved'),
 (decl+create+'let {value,count}=a','requires move'),
 (decl+create+'let {value}=move(a)','every field'),
 (decl+create+'let {value:x,count:x}=move(a)','unique binding'),
 (decl+create+'let {value:x,value:y}=move(a)','every field'),
 (decl+create+'let {value:_,fake:_}=move(a)','every field'),
 (decl+create+'print(a.count)','TERN-E0209'),
 ('own struct Box { value:Text, count:Int }\nvar a=Box(value:text.new("x"),count:1)\na.count=2','TERN-E0209'),
 (decl+'let v=text.new("x")\nlet b=Box(value:v,count:1)','affine or borrowed'),
 (decl+'let b=Box(value:collections.list(1),count:1)','TERN-E0201'),
 (decl+'let b=Box(value:text.new("x"))','every field'),
 (decl+'own struct Other{value:Text,count:Int}\nlet a=Box(value:text.new("x"),count:1)\nlet b:Other=move(a)','TERN-E0201'),
 (decl+'fn bad(v:Own<Box>)->Int{return v.count}','TERN-E0209'),
 ('struct Copy {n:Int}\nfn bad(v:Own<Copy>){}','own struct'),
 (decl+'fn bad(x:Option<Box>){}','copyable'),
 (decl+'fn bad(x:Array<Box,1>){}','copyable'),
 (decl+create+'borrow a as r{print(1)}','TERN-E'),
 (decl+'async fn bad(){let a=Box(value:text.new("x"),count:1)}','TERN-E0220'),
 (decl+'fn helper(){let a=Box(value:text.new("x"),count:1)\nwhile true{}}\nasync fn bad(){helper()}','TERN-E0220'),
 (decl+create+'if true {let b=move(a)} else {print(0)}','availability differs'),
 (decl+create+'let {value,count}=move(a)\nlet b=move(value)\nlet c=move(value)','moved'),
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
 (p/'helpers.tern').write_text('use std.text\npub own struct Message { title:Text, code:Int }\npub fn create()->Message{return Message(title:text.new("Halo"),code:0)}\npub fn count(a:Message)->Int{let {title,code:_}=move(a)\nreturn text.chars(title)}\n')
 src.write_text('use std.text\nuse helpers as h\nlet a:Own<h.Message> = h.create()\nprint(h.count(move(a)))\nassert(text.live()==0)\n')
 assert call(p,CLI,'run',src,'--profile','size')=='4\n'
 call(p,CLI,'build',src,'--target','wasm','-o',wasm);assert call(p,'node',HOST,wasm)=='4\n';executions+=2
 lib=p/'kit';lib.mkdir();(lib/'ternscript.toml').write_text('[project]\nname="kit"\nversion="1.0.0"\n');(lib/'main.tern').write_text((p/'helpers.tern').read_text())
 call(lib,CLI,'pkg','pack')
 app=p/'app';app.mkdir();(app/'ternscript.toml').write_text('[project]\nname="app"\nversion="1.0.0"\n');(app/'main.tern').write_text('use std.text\nuse kit\nlet a:Own<kit.Message> = kit.create()\nprint(kit.count(move(a)))\nassert(text.live()==0)\n')
 call(app,CLI,'pkg','install',lib/'kit-1.0.0.ternpkg')
 assert call(app,CLI,'run','--locked')=='4\n'
 call(app,CLI,'build',app/'main.tern','--target','wasm','-o',app/'app.wasm');assert call(app,'node',HOST,app/'app.wasm')=='4\n';executions+=2
print(f'PASS {checks} owning record CLI operations; {executions} real native/Wasm executions.')
