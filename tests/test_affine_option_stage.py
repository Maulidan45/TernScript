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
 ('fn hidden(){let a:Option<Text> = None()}\nasync fn tasker(){hidden()}','TERN-E0220'),
 ('let a:Option<Text> = None()\nprint(a)','TERN-E'),
]
with tempfile.TemporaryDirectory(prefix='tern-stage-option-') as temp:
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
