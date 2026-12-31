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
 ('fn hidden(){let a:Option<Option<Text>> = None()}\nasync fn tasker(){hidden()}','TERN-E0220'),
 ('let a:Option<Option<Text>>=None()\nif true {let b=move(a)} else {print(0)}','TERN-E'),
 ('fn f(a:Option<Option<Option<Option<Option<Option<Option<Option<Text>>>>>>>>){}','bounded shape'),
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
