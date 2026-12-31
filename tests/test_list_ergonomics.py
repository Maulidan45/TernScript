#!/usr/bin/env python3
"""Concise List<Int> syntax and safe Option over real native/Wasm ABI."""
import os
import json,pathlib,tempfile,subprocess,random
ROOT=pathlib.Path(__file__).resolve().parents[1];CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
count=0
def check(condition,detail=None):
 global count
 assert condition,detail
 count+=1
def test(code,want="ok\n",error=None,trap=None,profile="release"):
 with tempfile.TemporaryDirectory() as d:
  p=pathlib.Path(d);f=p/"main.tern";f.write_text("use std.collections\n"+code)
  for target in ("native","wasm"):
   if error:
    r=subprocess.run([CLI,"check",f,"--target",target],capture_output=True,text=True,timeout=30)
    check(r.returncode!=0 and error in r.stdout+r.stderr,(code,target,r));continue
   if target=="native":
    r=subprocess.run([CLI,"run",f,"--profile",profile],capture_output=True,text=True,timeout=45)
   else:
    wasm=p/"app.wasm"
    b=subprocess.run([CLI,"build",f,"--target","wasm","--profile",profile,"-o",wasm],capture_output=True,text=True,timeout=45)
    assert b.returncode==0,(code,b)
    r=subprocess.run(["node",ROOT/"targets/wasm/run.mjs",wasm],capture_output=True,text=True,timeout=45)
   if trap:
    check(r.returncode!=0 and trap in r.stderr,(code,target,r))
   else:check(r.returncode==0 and r.stdout==want,(code,target,r))
base='''fn stamp(value:Int)->Int {
 print(value)
 return value
}
var v=collections.list(stamp(1),stamp(2),collections.live())
assert(len(v)==3)
assert(v[0]==1)
assert(v[1]==2)
assert(v[2]==0)
v[stamp(1)]=stamp(9)
assert(v[1]==9)
borrow mut v as r {
 r[2]=(-9223372036854775807-1)
 assert(len(r)==3)
 assert(r[2]==(-9223372036854775807-1))
}
borrow v as r {assert(r[1]==9)}
let snap=collections.clone(v)
v[0]=9223372036854775807
assert(snap[0]==1)
assert(v[0]==9223372036854775807)
match collections.try_get(v,0) {
 Some(x) => assert(x==9223372036854775807)
 None => assert(false)
}
match collections.try_get(v,-1) {
 Some(x) => assert(false)
 None => print("none")
}
match collections.try_pop(v) {
 Some(x) => assert(x==(-9223372036854775807-1))
 None => assert(false)
}
assert(len(v)==2)
print("ok")
'''
for profile in ["debug","size","release"]:
 test(base,want="1\n2\n1\n9\nnone\nok\n",profile=profile)
test('''var v=collections.list()
let empty:Option<Int> = collections.try_pop(v)
match empty {
 Some(x) => assert(false)
 None => {}
}
for i in 0..1500 {
 let t=collections.list(i,i+1)
 assert(len(t)==2)
 assert(t[1]==i+1)
 match collections.try_get(t,9223372036854775807) {
    Some(x) => assert(false)
    None => {}
 }
}
assert(collections.live()==1)
collections.push(v,42)
borrow mut v as r {
 match collections.try_pop(r) {
   Some(x) => assert(x==42)
   None => assert(false)
 }
}
assert(len(v)==0)
print("ok")''')
test('''fn consume(a:List<Int>)->Int=len(a)
let prior=collections.list(7,8)
let v=collections.list(consume(move(prior)),collections.live())
assert(v[0]==2)
assert(v[1]==0)
assert(collections.live()==1)
print("ok")''')
test('''var a=[2,3]
a[0]=7
assert(len(a)==2)
assert(a[0]==7)
struct Wrap { values:Array<Int,2> }
var w=Wrap(values:[4,5])
w.values[1]=8
assert(w.values[1]==8)
print("ok")''')
test('let v=collections.list('+','.join(str(i) for i in range(1024))+')\nassert(len(v)==1024)\nassert(v[1023]==1023)\nprint("ok")')
for code,err in [
 ('let v=collections.list(1,true)',"TERN-E0201"),
 ('let v=collections.list('+','.join('0' for _ in range(1025))+')',"TERN-E0204"),
 ('let v=collections.list(3)\nv[0]=9',"TERN-E0206"),
 ('var v=collections.list(3)\nborrow v as r {r[0]=9}',"TERN-E0206"),
 ('var v=collections.list(3)\nborrow mut v as r {v[0]=9}',"TERN-E0212"),
 ('var v=collections.list(3)\nborrow mut v as r {print(v[0])}',"TERN-E0212"),
 ('var v=collections.list(3)\nborrow v as r {print(len(v))}',"TERN-E0212"),
 ('let v=collections.list(3)\nlet x=move(v)\nprint(v[0])',"TERN-E0212"),
 ('let v=collections.list(3)\nlet x=move(v)\nprint(len(v))',"TERN-E0212"),
 ('fn consume(v:List<Int>)->Int=len(v)\nvar v=collections.list(3)\nprint(v[consume(move(v))])',"TERN-E0212"),
 ('fn consume(v:List<Int>)->Int=len(v)\nvar v=collections.list(3)\nv[consume(move(v))]=3',"TERN-E0212"),
 ('fn consume(v:List<Int>)->Int=len(v)\nvar v=collections.list(3)\nv[0]=consume(move(v))',"TERN-E0212"),
 ('let v=collections.list(3)\nprint(v[true])',"TERN-E0201"),
 ('var v=collections.list(3)\nv[0]=false',"TERN-E0201"),
 ('let v=collections.list(3)\nlet x=collections.try_pop(v)',"TERN-E0206"),
 ('var v=collections.list(3)\nborrow v as r {let x=collections.try_pop(r)}',"TERN-E0206"),
 ('fn consume(v:List<Int>)->Int=len(v)\nvar v=collections.list(3)\nlet x=collections.try_get(v,consume(move(v)))',"TERN-E0212"),
 ('print(len(collections.list(1)))',"TERN-E0211"),
 ('print(collections.list(1)[0])',"TERN-E0211"),
 ('var v=collections.list(3)\nv[0][0]=8',"TERN-E0209"),
 ('var v=collections.list(3)\nlet u=move(v)\nv[0]=9',"TERN-E0212"),
 ('let v=collections.list(3)\nlet x=collections.list(move(v))',"TERN-E0201"),
]:
 test(code,error=err)
for code in [
 'let v=collections.list(1)\nprint(v[-1])',
 'var v=collections.list(1)\nv[9223372036854775807]=2',
 'fn bad()->Int {assert(false)\nreturn 0}\nvar v=collections.list(1)\nv[1]=bad()',
 'fn bad()->Int {assert(false)\nreturn 0}\nvar v=collections.list()\nv[-1]=bad()',
]:
 test(code,trap="TERN-R0502")
# Differential randomized sequence of assignment and safe reads.
rng=random.Random(20261229)
for _ in range(3):
 vals=[rng.randrange(-100000,100000) for _ in range(6)]
 code=['var v=collections.list('+','.join(map(str,vals))+')']
 for i in range(80):
  k=rng.randrange(-1,8)
  if 0<=k<len(vals):
   n=rng.randrange(-100000,100000);vals[k]=n
   code.append(f'v[{k}]={n}')
   code.append(f'match collections.try_get(v,{k}) {{Some(x) => assert(x=={n})\nNone => assert(false)}}')
  else:
   code.append(f'match collections.try_get(v,{k}) {{Some(x) => assert(false)\nNone => {{}}}}')
 for x in vals[::-1]:code.append(f'match collections.try_pop(v) {{Some(n) => assert(n=={x})\nNone => assert(false)}}')
 code+=['assert(len(v)==0)','print("ok")']
 test('\n'.join(code))
with tempfile.TemporaryDirectory() as d:
 p=pathlib.Path(d)/"main.tern"
 p.write_text('use std.collections\nvar v=collections.list(1,2)\nv[0]=3\nprint(len(v))\nprint(v[0])\nlet x=collections.try_pop(v)')
 ctx=json.loads(subprocess.check_output([CLI,"context",p]))
 ops=ctx["text_ir"]
 check({"collections.list","collections.len","collections.get","collections.try_pop"}<={x["op"] for x in ops},ops)
 check(any(x["op"]=="collections.list" and len(x["operands"])==2 for x in ops),ops)
 check("memory.list" in ctx["effects"]["required"])
print(f"{count} concise List<Int> native/Wasm syntax, ordered evaluation, Option, bounds, ownership and randomized checks passed")
