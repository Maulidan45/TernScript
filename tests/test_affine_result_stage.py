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
 ('fn hidden(){let a:Result<Text,Int> = Err(1)}\nasync fn tasker(){hidden()}','TERN-E0220'),
 ('let a:Result<Text,Int> = Err(1)\nprint(a)','TERN-E'),
 ('let a:Result<Text,Int> = Err(1)\nif true {let b=move(a)} else {print(0)}','availability differs across control-flow join'),
 ('fn take(a:Result<Text,Int>)->Bool{return true}\nlet a:Result<Text,Int> = Err(1)\nassert(true || take(move(a)))','availability differs across control-flow join'),
 ('let a:Result<Text,Int> = Err(1)\nlet b:Result<Text,Bool> = move(a)','TERN-E0201'),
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
