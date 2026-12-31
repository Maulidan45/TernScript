#!/usr/bin/env python3
"""Development-stage LLVM emitter test; not a full CLI/release gate."""
import pathlib,subprocess,tempfile,re,os
ROOT=pathlib.Path(__file__).resolve().parents[1]
EMIT=ROOT/'target/debug/examples/affine_ir'
LLD=os.environ.get('TERN_WASM_LD')
assert LLD and pathlib.Path(LLD).is_file()
CLI=(ROOT/'tools/cli/src/unix_main.rs').read_text()
IMPORTS=re.search(r'fs::write\(&imports, "([^"]+)"\)',CLI)[1].replace(r'\n','\n')
checks=executions=0
def call(*args,ok=True,why=None):
 global checks
 r=subprocess.run(list(map(str,args)),capture_output=True,text=True,timeout=30)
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
 (decl+'fn helper(){let a=Box(value:text.new("x"),count:1)}\nasync fn bad(){helper()}','TERN-E0220'),
 (decl+create+'if true {let b=move(a)} else {print(0)}','availability differs'),
 (decl+create+'let {value,count}=move(a)\nlet b=move(value)\nlet c=move(value)','moved'),
]
with tempfile.TemporaryDirectory(prefix='tern-stage-result-') as temp:
 p=pathlib.Path(temp);src=p/'main.tern';obj=p/'program.o';exe=p/'program';wasm=p/'program.wasm';allow=p/'imports.txt';allow.write_text(IMPORTS)
 for source,want in positive:
  src.write_text(source)
  for profile in ('debug','release','size'):
   call(EMIT,src,'native',obj,profile)
   call('cc','-pie','-Wl,--gc-sections','-Wl,-z,relro,-z,now',obj,ROOT/'dist/libtern_text.a','-lpthread','-ldl','-lrt','-lm','-o',exe)
   assert call(exe)==want
   executions+=1
   call(EMIT,src,'wasm',obj,profile)
   link=['-flavor','wasm'] if pathlib.Path(LLD).name=='rust-lld' else []
   call(LLD,*link,'--no-entry','--export=tern_main','--export-memory','--gc-sections','-z','stack-size=1048576',f'--allow-undefined-file={allow}',obj,'-o',wasm)
   assert call('node',ROOT/'targets/wasm/run.mjs',wasm)==want
   executions+=1
 for source,why in negative:
  src.write_text(prefix+source)
  for target in ('native','wasm'):call(EMIT,src,target,ok=False,why=why)
print(f'PASS {checks} stage emit/link/run/denial operations; {executions} real native/Wasm executions.')
