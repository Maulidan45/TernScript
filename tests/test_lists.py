#!/usr/bin/env python3
"""Real native/Wasm List<Int> differential, restricted typing and direct native ABI."""
import pathlib,sys,subprocess,tempfile,os,json,random
ROOT=pathlib.Path(__file__).resolve().parents[1];CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
checks=0
def check(ok,detail=None):
    global checks
    assert ok,detail
    checks+=1
def test(code,want="ok\n",err=None,trap=None,profile=None,target=None,manifest=None,env=None,wasm_node_flags=()):
    with tempfile.TemporaryDirectory() as d:
        p=pathlib.Path(d)/"main.tern";p.write_text("use std.collections\n"+code)
        if manifest:(p.parent/"ternscript.toml").write_text(manifest)
        cmd=[CLI,"check" if err else "run",p]
        if profile:cmd+=["--profile",profile]
        if target:cmd+=["--target",target]
        r=subprocess.run(cmd,capture_output=True,text=True,timeout=45,env=env)
        if err:check(r.returncode!=0 and err in r.stdout+r.stderr,(code,r))
        elif trap:check(r.returncode==75 and trap in r.stderr,(code,r))
        else:check(r.returncode==0 and r.stdout==want,(code,r))
        # Native-only DB integration remains native; all common success, trap,
        # and compile-negative cases must also pass on actual Wasm.
        if manifest is None and target is None:
            wasm=p.with_suffix(".wasm")
            wc=[CLI,"check" if err else "build",p,"--target","wasm"]
            if not err:wc+=["-o",wasm]
            if profile:wc+=["--profile",profile]
            w=subprocess.run(wc,capture_output=True,text=True,timeout=45)
            if err:
                check(w.returncode!=0 and err in w.stdout+w.stderr,(code,w))
            else:
                assert w.returncode==0,(code,w)
                w=subprocess.run(["node",*wasm_node_flags,ROOT/"targets/wasm/run.mjs",wasm],capture_output=True,text=True,timeout=45)
                if trap:check(w.returncode!=0 and "TERN-R0502" in w.stderr and trap in w.stderr,(code,w))
                else:check(w.returncode==0 and w.stdout==r.stdout==want,(code,w,r))

test('''fn create(n:Int)->List<Int> {
 var v:List<Int> = collections.list()
 for i in 0..n {collections.push(v,i*2)}
 return move(v)
}
fn size(v:List<Int>)->Int=collections.len(v)
var v=create(10)
assert(collections.len(v)==10)
borrow mut v as edit {
 collections.set(edit,2,-99)
 collections.push(edit,42)
}
let copy=collections.clone(v)
assert(collections.get(copy,2)==-99)
assert(collections.pop(v)==42)
assert(collections.len(copy)==11)
borrow v as r {assert(collections.get(r,2)==-99)}
let moved=move(v)
v=collections.list()
v=move(v)
assert(collections.live()==3)
assert(size(move(moved))==10)
assert(size(move(copy))==11)
collections.clear(v)
assert(collections.len(v)==0)
assert(collections.live()==1)
print("ok")''')
test('''fn choose(a:List<Int>,b:List<Int>,flag:Bool)->List<Int> {
 if flag {return move(a)}
 return move(b)
}
let v=choose(collections.list(),collections.list(),false)
assert(collections.live()==1)
print("ok")''')
test('''fn f(flag:Bool)->Int {
 let v=collections.list()
 if flag {let moved=move(v)}
 return collections.live()
}
assert(f(true)==0)
assert(f(false)==1)
assert(collections.live()==0)
for i in 0..1500 {
 var v=collections.list()
 collections.push(v,i)
 assert(collections.live()==1)
}
assert(collections.live()==0)
var n=0
while n<1500 {
 let v=collections.list()
 n+=1
}
assert(collections.live()==0)
print("ok")''')
test('''fn early(flag:Bool)->List<Int> {
 var v=collections.list()
 collections.push(v,12)
 borrow v as loan {
    let copy=collections.clone(loan)
    if flag {return move(copy)}
 }
 return move(v)
}
let x=early(true)
let y=early(false)
assert(collections.live()==2)
assert(collections.get(x,0)==12)
assert(collections.get(y,0)==12)
print("ok")''')
test('''use std.text
var v=collections.list()
let t=text.new("halo")
collections.push(v,99)
assert(text.live()==1)
assert(collections.live()==1)
assert(text.bytes(t)==4)
assert(collections.get(v,0)==99)
print("ok")''')
test('''use std.db
let v=collections.list()
assert(collections.live()==1)
assert(db.query("SELECT 42")==42)
print("ok")''',manifest="[permissions]\ndatabase_memory=true\n",env={**os.environ,"TERN_ALLOW_DB":"memory"})
for profile in ["debug","release","size"]:
    test('''var v=collections.list()
collections.push(v,(-9223372036854775807-1))
collections.push(v,9223372036854775807)
assert(collections.get(v,0)==(-9223372036854775807-1))
assert(collections.pop(v)==9223372036854775807)
for i in 0..1500 {
 let old=move(v)
 v=collections.clone(old)
 assert(collections.live()==2)
}
assert(collections.live()==1)
print("ok")''',profile=profile)
for code,err in [
    ('let v:List<Float> = collections.list()',"TERN-E0201"),
    ('let v=collections.list()\nlet b=v',"TERN-E0212"),
    ('let v=collections.list()\nlet b=move(v)\nprint(collections.len(v))',"TERN-E0212"),
    ('let v=collections.list()\ncollections.push(v,1)',"TERN-E0206"),
    ('let v=collections.list()\ncollections.pop(v)',"TERN-E0206"),
    ('var v=collections.list()\nborrow v as r {collections.set(r,0,1)}',"TERN-E0206"),
    ('var v=collections.list()\nborrow mut v as r {print(collections.len(v))}',"TERN-E0212"),
    ('var v=collections.list()\nborrow mut v as r {let b=move(r)}',"TERN-E0211"),
    ('var v=collections.list()\nborrow v as r {let b=r}',"TERN-E0212"),
    ('collections.list()',"TERN-E0212"),
    ('let v=collections.list()\ncollections.clone(v)',"TERN-E0212"),
    ('let v=collections.list()\nlet x=Some(move(v))',"TERN-E0201"),
    ('let v=collections.list()\nlet x=[move(v)]',"TERN-E0201"),
    ('struct Rec {v:List<Int>}\nprint(1)',"TERN-E"),
    ('let v=collections.list()\nwhile true {let x=move(v)}',"TERN-E0212"),
    ('fn f(v:List<Int>)->List<Int> = v\nlet x=f(collections.list())',"TERN-E0212"),
    ('fn f(v:List<Int>)->Int=collections.len(v)\nvar v=collections.list()\ncollections.push(v,f(move(v)))',"TERN-E0212"),
    ('fn f(v:List<Int>)->Int=collections.len(v)\nvar v=collections.list()\nprint(collections.get(v,f(move(v))))',"TERN-E0212"),
    ('use std.text\nlet t=text.new("x")\nprint(collections.len(t))',"TERN-E0211"),
    ('let v=collections.list()\nprint(collections.get(v,"x"))',"TERN-E0201"),
    ('let v=collections.list()\nprint(collections.len(collections.clone(v)))',"TERN-E0211"),
    ('fn f(v:List<Int>)->Int=collections.len(v)\nvar v=collections.list()\nborrow v as r {print(f(r))}',"TERN-E0201"),
    ('use std.task\nfn f(){let v=collections.list()\nwhile true{print(len(v))}}\nasync fn a(){f()}',"TERN-E0220"),
    ('use std.task\nasync fn a(){let v=collections.list(1)\nborrow v as r{await task.sleep(0)\nprint(r[0])}}',"TERN-E0220"),
]:test(code,err=err)
test('let v=collections.list()\nprint(collections.len(v))',want="0\n")
for code,trap in [
    ('let v=collections.list()\nprint(collections.get(v,0))',"index out of bounds"),
    ('let v=collections.list()\nprint(collections.get(v,-1))',"index out of bounds"),
    ('var v=collections.list()\ncollections.set(v,9223372036854775807,5)',"index out of bounds"),
    ('var v=collections.list()\nprint(collections.pop(v))',"cannot pop empty"),
    ('var v=collections.list()\nfor i in 0..131073 {collections.push(v,i)}',"length limit exceeded"),
    ('\n'.join(f"let v{i}=collections.list()" for i in range(1025)),"too many live"),
    ('var v=collections.list()\nfor i in 0..131072 {collections.push(v,i)}\n'+'\n'.join(f"let v{i}=collections.clone(v)" for i in range(64)),"capacity budget"),
]:test(code,trap=trap)
# A pop keeps reserved capacity charged; clearing frees that budget.
full='var v=collections.list()\nfor i in 0..131072 {collections.push(v,i)}\n'+'\n'.join(f"let full{i}=collections.clone(v)" for i in range(63))
# Optional diagnostic engine mode for this exact memory-pressure trap.
# Default regression and CI retain normal Node settings. See investigation
# docs/list-engine-alpha69.md; this flag does not alter expected behavior.
stress_flags=("--liftoff-only",) if os.environ.get("TERN_LIST_STRESS_BASELINE")=="1" else ()
test(full+'\nprint(collections.pop(v))\nvar extra=collections.list()\ncollections.push(extra,1)',trap="capacity budget",wasm_node_flags=stress_flags)
test(full+'\ncollections.clear(v)\nvar extra=collections.list()\ncollections.push(extra,1)\nassert(collections.get(extra,0)==1)\nprint("ok")')
# Differential randomized vector operations, no hidden arbitrary cross-process behavior.
rng=random.Random(8582)
for run in range(3):
    values=[];lines=['var v=collections.list()']
    for i in range(160):
        op=rng.randrange(5)
        if op==0 or not values:
            n=rng.randrange(-100000,100000);values.append(n);lines.append(f'collections.push(v,{n})')
        elif op==1:
            n=values.pop();lines.append(f'assert(collections.pop(v)=={n})')
        elif op==2:
            k=rng.randrange(len(values));n=rng.randrange(-100000,100000);values[k]=n;lines.append(f'collections.set(v,{k},{n})')
        elif op==3:
            k=rng.randrange(len(values));lines.append(f'assert(collections.get(v,{k})=={values[k]})')
        else:
            values=[];lines.append('collections.clear(v)')
        lines.append(f'assert(collections.len(v)=={len(values)})')
    test('\n'.join(lines+['print("ok")']))
with tempfile.TemporaryDirectory() as d:
    p=pathlib.Path(d);f=p/"main.tern";m=p/"util.tern"
    m.write_text('use std.collections\npub fn create()->List<Int> {var v=collections.list()\ncollections.push(v,42)\nreturn move(v)}')
    f.write_text('use util\nuse std.collections\nlet v=util.create()\nprint(collections.get(v,0))')
    r=subprocess.run([CLI,"run",f],capture_output=True,text=True)
    check(r.returncode==0 and r.stdout=="42\n",r)
    wasm=p/"app.wasm"
    subprocess.run([CLI,"build",f,"--target","wasm","-o",wasm],check=True)
    check(subprocess.check_output(["node",ROOT/"targets/wasm/run.mjs",wasm],text=True)=="42\n")
    f0=p/"lint.tern"
    f0.write_text("use std.collections\nvar v=collections.list()\ncollections.push(v,7)\nassert(collections.pop(v)==7)")
    check(json.loads(subprocess.check_output([CLI,"lint",f0,"--format","json"]))=={"warnings":[]})
    ctx=json.loads(subprocess.check_output([CLI,"context",f]))
    check("memory.list" in ctx["effects"]["required"] and {"collections.list","collections.push","collections.move","collections.get"}<={x["op"] for x in ctx["text_ir"]})
    # Direct C ABI with forged/cross-kind/stale handles. Process must trap.
    c=p/"abi.c";exe=p/"abi"
    c.write_text(r'''
#include <stdint.h>
#include <stdlib.h>
extern int64_t tern_list_list(void);
extern int64_t tern_list_len(int64_t);
extern int64_t tern_text_new(const char*);
extern int64_t tern_text_bytes(int64_t);
extern void tern_list_drop(int64_t);
extern void tern_list_push(int64_t,int64_t);
int main(int argc,char**argv) {
  int64_t v=tern_list_list();
  if(v>=0) return 3;
  switch(atoi(argv[1])) {
    case 0: tern_list_len(0); break;
    case 1: tern_list_len(tern_text_new("x")); break;
    case 2: tern_text_bytes(v); break;
    case 3: tern_list_drop(v); tern_list_drop(v); break;
    case 4: tern_list_drop(v); tern_list_push(v,9); break;
    case 5: tern_list_len(-999999); break;
    case 6: tern_list_drop(v); tern_list_drop(0); return tern_list_list()==v;
  }
  return 2;
}''')
    subprocess.run(["cc",c,CLI.parent/"libtern_text.a","-ldl","-lpthread","-lm","-o",exe],check=True)
    for i in range(6):
        r=subprocess.run([exe,str(i)],capture_output=True,text=True)
        check(r.returncode==75 and ("TERN-R0502" in r.stderr or (i==2 and "TERN-R0501" in r.stderr)),r)
    check(subprocess.run([exe,"6"]).returncode==0)
print(f"{checks} dynamic List<Int> native/Wasm ownership, checked bounds, quotas, cross-kind ABI, modules and randomized-operation checks passed")
