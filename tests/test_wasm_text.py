#!/usr/bin/env python3
"""Native/Wasm Text differential, ownership rejection and compiled UI tests."""
import os
import pathlib, subprocess, tempfile, random, json
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
HOST=ROOT/"targets/wasm/run.mjs"
count=0
def check(ok,detail=None):
 global count
 assert ok,detail
 count+=1
def run(args,timeout=40):
 return subprocess.run(args,capture_output=True,text=True,timeout=timeout)
def test(source,expected=None,trap=False,profile="release"):
 with tempfile.TemporaryDirectory() as d:
  p=pathlib.Path(d);src=p/"main.tern";wasm=p/"a.wasm"
  src.write_text("use std.text\n"+source,encoding="utf8")
  r=run([CLI,"build",src,"--target","wasm","--profile",profile,"-o",wasm])
  assert r.returncode==0,(source,r)
  w=run(["node",HOST,wasm])
  n=run([CLI,"run",src,"--profile",profile])
  if trap:check(w.returncode!=0 and n.returncode==75 and "TERN-R0501" in w.stderr and "TERN-R0501" in n.stderr,(n,w))
  else:check(w.returncode==n.returncode==0 and w.stdout==n.stdout==expected,(n,w,expected))
base='''fn transform(t:Text)->Text {
 var own_value=move(t)
 let suffix=text.new(" é🌊")
 text.append_text(own_value,suffix)
 return text.replace(own_value,"é","漢")
}
fn show() {
 let t=transform(text.new("Halo"))
 assert(text.bytes(t)==12)
 assert(text.chars(t)==7)
 assert(text.find(t,"🌊")==6)
 assert(text.find(t,"absent")==-1)
 assert(text.find(t,"")==0)
 assert(text.contains(t,"漢🌊"))
 let part=text.slice(t,5,7)
 text.print(part)
 var x=text.clone(t)
 text.append_text(x,x)
 assert(text.chars(x)==14)
 borrow mut x as loan_value {
    let snap=text.concat(loan_value,t)
    assert(text.chars(snap)==21)
    text.print(snap)
 }
 let empty=text.slice(t,7,7)
 assert(text.bytes(empty)==0)
 print(text.live())
}
show()
assert(text.live()==0)
let u=text.new("🌊a")
let r=text.replace(u,"","-")
text.print(r)
let q=text.replace(u,"a","$&")
text.print(q)
let bom=text.new("﻿x")
assert(text.bytes(bom)==4)
assert(text.chars(bom)==2)
text.print(bom)
'''
for profile in ["debug","release","size"]:
 test(base,"漢🌊\nHalo 漢🌊Halo 漢🌊Halo 漢🌊\n4\n-🌊-a-\n🌊$&\n﻿x\n",profile=profile)
 test('''fn pass(t:Text)->Text=move(t)
fn f(flag:Bool)->Text {
 let a=text.new("a")
 let b=text.new("b")
 if flag {return move(a)}
 return move(b)
}
let a=pass(f(true))
let b=pass(f(false))
assert(text.live()==2)
text.print(a)
text.print(b)
''',"a\nb\n",profile=profile)
test('''for i in 0..3000 {
 let t=text.new("hello🌊")
 let r=text.replace(t,"hello","hi")
 let end=text.slice(r,2,3)
 assert(text.equals(end,"🌊"))
 assert(text.live()==3)
}
assert(text.live()==0)
print("ok")
''',"ok\n")
test('let t=text.new("a🌊")\nlet u=text.slice(t,0,3)',trap=True)
test('let t=text.new("a🌊")\nlet u=text.slice(t,-1,0)',trap=True)
test('let t=text.new("a🌊")\nlet u=text.slice(t,9223372036854775807,9223372036854775807)',trap=True)
test('var t=text.new("a")\nfor i in 0..20 {text.append_text(t,t)}\ntext.append_text(t,t)',trap=True)
test('var t=text.new("a")\nfor i in 0..20 {text.append_text(t,t)}\nlet u=text.concat(t,t)',trap=True)
test('var t=text.new("a")\nfor i in 0..20 {text.append_text(t,t)}\nlet u=text.replace(t,"a","aaaa")',trap=True)
test('var t=text.new("a")\nfor i in 0..20 {text.append_text(t,t)}\nlet u=text.replace(t,"","a")',trap=True)
test("\n".join(f'let a{i}=text.new("")' for i in range(1025)),trap=True)
test('var t=text.new("a")\nfor i in 0..20 {text.append_text(t,t)}\n'+"\n".join(f'let a{i}=text.clone(t)' for i in range(64)),trap=True)
rng=random.Random(20261229)
for i in range(3):
 code=['var t=text.new("🌊")']
 value="🌊"
 for _ in range(50):
  choice=rng.randrange(4)
  if choice==0:
   code.append('text.append(t,"漢")');value+="漢"
  elif choice==1:
   code.append('t=text.replace(t,"漢","é")');value=value.replace("漢","é")
  elif choice==2:
   n=rng.randrange(len(value)+1)
   code.append(f't=text.slice(t,0,{n})');value=value[:n]
  else:
   code.append('t=move(t)')
  code.append('assert(text.live()==1)')
 code.append('text.print(t)')
 test("\n".join(code),value+"\n")
# Affine checker and new UI typed resource ops.
for code,error in [
 ('let t=text.new("x")\nlet u=t','TERN-E0212'),
 ('let t=text.new("x")\nlet u=move(t)\ntext.print(t)','TERN-E0212'),
 ('let t=text.new("x")\ntext.clone(t)','TERN-E0212'),
 ('use std.ui\nlet t=ui.read_text("x")\nlet u=t','TERN-E0212'),
 ('use std.ui\nui.set_text_owned("x","str")','TERN-E0211'),
 ('use std.ui\nui.set_text_owned("x",text.new("x"))','TERN-E0211'),
 ('use std.ui\nlet t=text.new("x")\nlet u=move(t)\nui.set_text_owned("x",t)','TERN-E0212'),
 ('use std.ui\nui.read_text("x")','TERN-E0212'),
 ('use std.ui\nfn consume(t:Text)->String="x"\nlet t=text.new("a")\nui.set_text_owned(consume(move(t)),t)','TERN-E0212'),
]:
 with tempfile.TemporaryDirectory() as d:
  p=pathlib.Path(d);f=p/"main.tern";f.write_text("use std.text\n"+code)
  (p/"ternscript.toml").write_text("[permissions]\nui_dom=true\n")
  r=run([CLI,"check",f,"--target","wasm"])
  check(r.returncode!=0 and error in r.stdout+r.stderr,(code,r))
# Actual UI Wasm, grant and host traps, independent instances.
with tempfile.TemporaryDirectory() as d:
 p=pathlib.Path(d);src=p/"main.tern";wasm=p/"ui.wasm"
 src.write_text((ROOT/"examples/text_ui/main.tern").read_text())
 (p/"ternscript.toml").write_text("[permissions]\nui_dom=true\n")
 r=run([CLI,"build",src,"--target","wasm","-o",wasm]);assert r.returncode==0,r
 ctx=json.loads(subprocess.check_output([CLI,"context",src,"--target","wasm"]))
 check({op["op"] for op in ctx["text_ir"]}>={"ui.read_text","ui.set_text_owned"})
 subprocess.run(["node",ROOT/"tests/test_wasm_text_ui.mjs",wasm],check=True,timeout=15)
 check(True)
 (p/"ternscript.toml").write_text("[permissions]\n")
 r=run([CLI,"check",src,"--target","wasm"])
 check(r.returncode!=0 and "ui_dom" in r.stderr,r)
print(f"{count} native/Wasm Text differential, quota, affine and UI checks passed")
