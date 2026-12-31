#!/usr/bin/env python3
"""Typed List<Float>/List<Bool> native/Wasm parity and checked word ABI."""
import os
import pathlib,tempfile,subprocess,json
ROOT=pathlib.Path(__file__).resolve().parents[1];CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
checks=0
def check(ok,detail=None):
 global checks
 assert ok,detail
 checks+=1
def test(src,err=None,trap=None,profile="release",want="ok\n"):
 with tempfile.TemporaryDirectory() as d:
  p=pathlib.Path(d);f=p/"main.tern";f.write_text("use std.collections\n"+src)
  for target in ("native","wasm"):
   if err:
    r=subprocess.run([CLI,"check",f,"--target",target],capture_output=True,text=True,timeout=45)
    check(r.returncode!=0 and err in r.stderr+r.stdout,(src,target,r));continue
   if target=="native":r=subprocess.run([CLI,"run",f,"--profile",profile],capture_output=True,text=True,timeout=45)
   else:
    wasm=p/"app.wasm"
    b=subprocess.run([CLI,"build",f,"--target","wasm","--profile",profile,"-o",wasm],capture_output=True,text=True,timeout=45)
    assert b.returncode==0,(src,b)
    r=subprocess.run(["node",ROOT/"targets/wasm/run.mjs",wasm],capture_output=True,text=True,timeout=45)
   if trap:check(r.returncode!=0 and trap in r.stderr,(src,target,r))
   else:check(r.returncode==0 and r.stdout==want,(src,target,r))
base='''fn f(v:List<Float>)->List<Float> = move(v)
fn b(v:List<Bool>)->List<Bool> = move(v)
var prices:List<Float> = f(collections.floats(1.25,-0.0,0.0/0.0))
var flags:List<Bool> = b(collections.bools(true,false))
var ints=collections.list(1,2,3)
assert(collections.live()==3)
assert(len(prices)==3)
assert(prices[0]==1.25)
assert(1.0/prices[1]<0.0)
assert(prices[2]!=prices[2])
assert(flags[0])
assert(!flags[1])
prices[0]=2.5
flags[1]=true
borrow mut prices as r {
 collections.push(r,-5.5)
 r[1]=-0.0
 assert(1.0/r[1]<0.0)
}
borrow mut flags as r {
 collections.set(r,0,false)
 assert(!r[0])
 collections.push(r,true)
}
let p=collections.clone(prices)
let q=collections.clone(flags)
assert(collections.live()==5)
assert(collections.get(p,0)==2.5)
assert(!q[0])
assert(collections.pop(prices)==-5.5)
assert(collections.pop(flags))
match collections.try_get(prices,0) {
 Some(x)=>assert(x==2.5)
 None=>assert(false)
}
match collections.try_get(flags,0) {
 Some(x)=>assert(!x)
 None=>assert(false)
}
match collections.try_get(prices,-1) {
 Some(x)=>assert(false)
 None=>{}
}
match collections.try_pop(flags) {
 Some(x)=>assert(x)
 None=>assert(false)
}
collections.clear(flags)
match collections.try_pop(flags) {
 Some(x)=>assert(false)
 None=>{}
}
assert(len(flags)==0)
assert(ints[2]==3)
print("ok")
'''
for profile in ["debug","release","size"]:test(base,profile=profile)
test('''for i in 0..1500 {
 let f=collections.floats(1.0,2.0)
 let b=collections.bools(true,false)
 let a=collections.list(i)
 assert(collections.live()==3)
 assert(f[1]==2.0)
 assert(b[0])
 assert(a[0]==i)
}
assert(collections.live()==0)
print("ok")''')
test('''var f=collections.floats()
var b=collections.bools()
assert(len(f)==0)
assert(len(b)==0)
collections.push(f,7.25)
collections.push(b,false)
let x:List<Float> = move(f)
let y:List<Bool> = move(b)
assert(x[0]==7.25)
assert(!y[0])
f=collections.floats(1.0)
b=collections.bools(true)
assert(collections.live()==4)
print("ok")''')
for code,err in [
 ('let a:List<String> = collections.list()', "TERN-E0200"),
 ('let a:List<Float> = collections.list()', "TERN-E0201"),
 ('let a:List<Bool> = collections.floats()', "TERN-E0201"),
 ('let a=collections.floats(1.5,1)', "TERN-E0201"),
 ('let a=collections.bools(true,1)', "TERN-E0201"),
 ('var a=collections.floats(1.5)\ncollections.push(a,1)', "TERN-E0201"),
 ('var a=collections.bools(false)\na[0]=1', "TERN-E0201"),
 ('var a=collections.floats(0.0)\ncollections.set(a,1,true)', "TERN-E0201"),
 ('var a=collections.floats(0.0)\na=collections.bools(false)', "TERN-E0201"),
 ('fn f(v:List<Bool>)->Bool=v[0]\nlet v=collections.floats(1.0)\nprint(f(move(v)))', "TERN-E0201"),
 ('let a=collections.floats(1.0)\nlet b=a', "TERN-E0212"),
 ('let a=collections.bools()\nlet b=move(a)\nprint(len(a))', "TERN-E0212"),
 ('var a=collections.floats(0.0)\nborrow a as r {r[0]=2.5}', "TERN-E0206"),
 ('let a=collections.bools(true)\nlet x=collections.try_pop(a)', "TERN-E0206"),
 ('let a=collections.floats(1.0)\nlet b=Some(move(a))', "TERN-E0201"),
 ('struct Bad {value:List<Bool>}\nprint(1)', "TERN-E"),
 ('use std.task\nasync fn a(){let v=collections.floats(1.0)\nborrow v as r{await task.sleep(0)\nprint(r[0])}}', "TERN-E0220"),
 ('fn c(v:List<Bool>)->Int=len(v)\nvar a=collections.bools(true)\nprint(a[c(move(a))])', "TERN-E0212"),
]:test(code,err=err)
test('let a=collections.floats()\nprint(a[0])',trap="index out of bounds")
test('var a=collections.bools()\nprint(collections.pop(a))',trap="cannot pop empty")
test('\n'.join(f'let x{i}=collections.{["list","floats","bools"][i%3]}()' for i in range(1025)),trap="too many live")
test('var f=collections.floats()\nvar i=collections.list()\nfor j in 0..131072 {collections.push(f,1.0)\ncollections.push(i,j)}\n'+'\n'.join(f'let x{j}=collections.clone({"f" if j%2==0 else "i"})' for j in range(63)),trap="capacity budget")
with tempfile.TemporaryDirectory() as d:
 p=pathlib.Path(d);f=p/"main.tern"
 f.write_text('use std.collections\nlet a=collections.floats(1.25)\nlet b=collections.bools(true)\nlet x=collections.try_get(a,0)\nprint(b[0])')
 ctx=json.loads(subprocess.check_output([CLI,"context",f]))
 check(any(x["op"]=="collections.floats" and x["result"]=="List<Float>" for x in ctx["text_ir"]),ctx)
 check(any(x["op"]=="collections.try_get" and x["result"]=="Option<Float>" for x in ctx["text_ir"]),ctx)
 check(any(x["op"]=="collections.bools" and x["result"]=="List<Bool>" for x in ctx["text_ir"]),ctx)
 c=p/"abi.c";exe=p/"abi"
 c.write_text(r'''
#include <stdint.h>
#include <stdlib.h>
extern int64_t tern_list_typed_list(int64_t);
extern int64_t tern_list_typed_clone(int64_t,int64_t);
extern int64_t tern_list_typed_get(int64_t,int64_t,int64_t);
extern int64_t tern_list_typed_len(int64_t,int64_t);
extern int64_t tern_list_len(int64_t);
extern void tern_list_typed_push(int64_t,int64_t,int64_t);
extern void tern_list_typed_set(int64_t,int64_t,int64_t,int64_t);
extern void tern_list_typed_drop(int64_t,int64_t);
extern void tern_list_drop(int64_t);
int main(int argc,char**argv) {
 int64_t f=tern_list_typed_list(1),b=tern_list_typed_list(2);
 switch(atoi(argv[1])) {
   case 0: tern_list_typed_list(3);break;
   case 1: tern_list_len(f);break;
   case 2: tern_list_typed_get(1,b,0);break;
   case 3: tern_list_typed_push(2,b,2);break;
   case 4: tern_list_typed_push(2,b,1);tern_list_typed_set(2,b,0,-1);break;
   case 5: tern_list_drop(f);break;
   case 6: tern_list_typed_drop(2,f);break;
   case 7: tern_list_typed_clone(0,b);break;
   case 8: tern_list_typed_drop(1,f);tern_list_typed_len(1,f);break;
   case 9:
     tern_list_typed_push(1,f,INT64_MIN);
     tern_list_typed_push(1,f,INT64_C(0x7ff8000000000011));
     if(tern_list_typed_get(1,f,0)!=INT64_MIN||tern_list_typed_get(1,f,1)!=INT64_C(0x7ff8000000000011))return 3;
     tern_list_typed_push(2,b,0);tern_list_typed_push(2,b,1);
     if(tern_list_typed_get(2,b,0)!=0||tern_list_typed_get(2,b,1)!=1)return 4;
     tern_list_typed_drop(1,f);tern_list_typed_drop(2,b);return 0;
 }
 return 2;
}''')
 subprocess.run(["cc",c,CLI.parent/"libtern_text.a","-ldl","-lpthread","-lm","-o",exe],check=True)
 for i in range(9):
  r=subprocess.run([exe,str(i)],capture_output=True,text=True)
  check(r.returncode==75 and "TERN-R0502" in r.stderr,r)
 check(subprocess.run([exe,"9"]).returncode==0)
print(f"{checks} typed List<Float>/List<Bool> native/Wasm semantics, mixed quotas, compile rejection and direct native ABI checks passed")
