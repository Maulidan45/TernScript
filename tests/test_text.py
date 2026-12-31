#!/usr/bin/env python3
"""Compile real native programs; verify lexical resource cleanup and rejection."""
import pathlib, subprocess, tempfile, os, random
root=pathlib.Path(__file__).resolve().parents[1]
cli=pathlib.Path(os.environ.get("TERN_TEST_CLI",root/"target/release/ternscript")).resolve()
count=0
def test(code, expect=None, error=None, trap=None, target=None, args=None, manifest=None, env=None, profiles=None):
 global count
 with tempfile.TemporaryDirectory() as d:
  p=pathlib.Path(d)/"main.tern"
  p.write_text("use std.text\n"+code,encoding="utf-8")
  cmd=["check","--format","json"] if error else ["run"]
  if target: cmd += ["--target",target]
  if args:cmd=args
  if manifest:(pathlib.Path(d)/"ternscript.toml").write_text(manifest)
  if profiles:cmd += ["--profile",profiles]
  r=subprocess.run([str(cli),*cmd],cwd=d,capture_output=True,text=True,timeout=45,env=env)
  if error:
   assert r.returncode!=0 and error in r.stdout+r.stderr,(code,r)
  elif trap:
   assert r.returncode==75 and trap in r.stderr,(code,r)
  else:
   assert r.returncode==0 and r.stdout==expect,(code,r)
  count+=1
test('''var t=text.new("Halo 🌊")
print(text.bytes(t))
print(text.chars(t))
text.append(t," 100%")
text.print(t)
text.print(textName())'''.replace("text.print(textName())",""),"9\n6\nHalo 🌊 100%\n")
test('''print("before")
let t=text.new("")
text.print(t)
print("after")''',"before\n\nafter\n")
test('''var t=text.new("a")
let u=move(t)
t=text.new("b")
assert(text.live()==2)
t=move(t)
assert(text.live()==2)
t=text.new("c")
assert(text.live()==2)
text.print(u)
text.print(t)''',"a\nc\n")
test('''var t=text.new("a")
borrow mut t as r {
    text.append(r,"b")
    let c=text.clone(r)
    assert(text.live()==2)
    text.print(c)
}
assert(text.live()==1)
borrow t as r {
    assert(text.equals(r,"ab"))
}
text.print(t)''',"ab\nab\n")
test('''fn f(flag:Bool)->Int {
    let t=text.new("a")
    if flag {
        let u=move(t)
        assert(text.live()==1)
    }
    return text.live()
}
assert(f(true)==0)
assert(text.live()==0)
assert(f(false)==1)
assert(text.live()==0)
print("ok")''',"ok\n")
test('''fn f(n:Int)->Int {
    let t=text.new("a")
    if n<=0 {return text.live()}
    return f(n-1)
}
assert(f(4)==5)
assert(text.live()==0)
print("ok")''',"ok\n")
test('''for i in 0..2200 {
    let t=text.new("x")
    assert(text.live()==1)
}
assert(text.live()==0)
for i in [1,2,3] {
    let t=text.new("x")
    assert(text.live()==1)
}
assert(text.live()==0)
var n=0
while n<1500 {
    let t=text.new("x")
    n+=1
}
assert(text.live()==0)
print("ok")''',"ok\n")
test('''fn f(flag:Bool)->Int {
    let t=text.new("outer")
    match Some(flag) {
        Some(v) => {
            let u=text.new("inner")
            if v {return text.live()}
        }
        None => {}
    }
    return text.live()
}
assert(f(true)==2)
assert(text.live()==0)
assert(f(false)==1)
assert(text.live()==0)
print("ok")''',"ok\n")
for code,err in [
 ('let t=text.new("x")\nlet u=t','TERN-E0212'),
 ('let t=text.new("x")\nlet u=move(t)\ntext.print(t)','TERN-E0212'),
 ('let t=text.new("x")\ntext.append(t,"y")','TERN-E0206'),
 ('var t=text.new("x")\nborrow t as r {text.append(r,"y")}','TERN-E0206'),
 ('var t=text.new("x")\nborrow mut t as r {text.print(t)}','TERN-E0212'),
 ('var t=text.new("x")\nborrow mut t as r {let u=move(r)}','TERN-E0211'),
 ('var t=text.new("x")\nborrow t as r {let u=r}','TERN-E0212'),
 ('text.new("x")','TERN-E0212'),
 ('let t=text.new("x")\ntext.clone(t)','TERN-E0212'),
 ('let t=text.new("x")\nmove(t)','TERN-E0212'),
 ('let t=text.new("x")\nlet a=Some(move(t))','TERN-E0201'),
 ('let t=text.new("x")\nif true {let u=move(t)}\ntext.print(t)','TERN-E0212'),
 ('let t=text.new("x")\nwhile true {let u=move(t)}','TERN-E0212'),
 ('use std.task\nfn f(){let t=text.new("x")\nwhile true{}}\nasync fn a(){f()}','TERN-E0220'),
 ('var t=text.new("x")\nborrow mut t as r {t=text.new("y")}','TERN-E0212')
]:test(code,error=err)
test('let t=text.new("x")\ntext.print(t)',"x\n")
test('''var t=text.new("x")
for i in 0..1100 {
    text.append(t,"'''+("x"*1024)+'''")
}''',trap="Text size limit exceeded")
test('''var t=text.new("x")
text.append(t,"y")''',expect="{\"warnings\":[]}\n",args=["lint","--format","json"])
test('''fn create()->Text=text.new("x")
fn pass(t:Text)->Text=move(t)
fn size(t:Text)->Int=text.bytes(t)
fn wrap(t:Text)->Text {
    var owned=move(t)
    text.append(owned,"🌊")
    return move(owned)
}
let t=wrap(pass(create()))
assert(text.bytes(t)==5)
assert(text.live()==1)
assert(size(move(t))==5)
assert(text.live()==0)
print("ok")''',"ok\n")
test('''fn pick(a:Text,b:Text,flag:Bool)->Text {
    if flag {return move(a)}
    return move(b)
}
let t=pick(text.new("a"),text.new("b"),false)
assert(text.live()==1)
text.print(t)''',"b\n")
test('''fn rec(t:Text,n:Int)->Text {
    if n<=0 {return move(t)}
    var u=move(t)
    text.append(u,"!")
    return rec(move(u),n-1)
}
let t=rec(text.new("x"),100)
assert(text.bytes(t)==101)
assert(text.live()==1)
text.print(textclone())'''.replace("text.print(textclone())","print(\"ok\")"),"ok\n")
test('fn f(t:Text)->Int=text.bytes(t)\nlet t=text.new("x")\nprint(f(t))',error="TERN-E0212")
test('fn f(t:Text)->Text=t\nlet x=f(text.new("x"))',error="TERN-E0212")
test('fn f(a:Text,b:Text){}\nlet t=text.new("x")\nf(move(t),move(t))',error="TERN-E0212")
test('fn f()->Text=text.new("x")\nf()',error="TERN-E0212")
test('fn f(t:Text)->Text=move(t)\nlet t=text.new("x")\nborrow t as r {let u=f(r)}',error="TERN-E0201")
test('fn f(t:Text)->Int=text.bytes(t)\nlet t=text.new("x")\nprint(f(move(t)))\ntext.print(t)',error="TERN-E0212")
# Real logical resource cap, no memory growth via leaked/dead owners.
test("\n".join(f'let x{i}=text.new("")' for i in range(1025)),trap="too many live Text owners")
test('var t=text.new("")\nfor i in 0..1024 {text.append(t,"'+("x"*1024)+'")}\n'+"\n".join(f"let x{i}=text.clone(t)" for i in range(64)),trap="Text payload budget exceeded")
test('''use std.db
let t=text.new("runtime combined")
assert(text.live()==1)
print(db.query("SELECT 42"))
text.print(t)''',"42\nruntime combined\n",manifest="[permissions]\ndatabase_memory=true\n",env={**os.environ,"TERN_ALLOW_DB":"memory"})
test('''use std.task
async fn worker(){await task.sleep(1)}
let t=text.new("task combined")
assert(task.run(worker)==0)
text.print(t)''',"task combined\n",manifest="[permissions]\ntask_schedule=true\n")
for profile in ["debug","size","release"]:
 test('''fn calc(flag:Bool)->Text {
  var t=text.new("a")
  for i in 0..20 {
   let x=move(t)
   t=text.clone(x)
   text.append(t,"b")
  }
  if flag {return move(t)}
  return text.new("c")
 }
 let x=calc(true)
 let y=calc(false)
 assert(text.live()==2)
 assert(text.bytes(x)==21)
 text.print(y)''',"c\n",profiles=profile)
# Generate deterministic legal programs with nested branches, transfers and replacement.
rng=random.Random(834726)
for run in range(5):
 lines=['var t=text.new("start")','assert(text.live()==1)']
 val="start"
 for step in range(100):
  op=rng.randrange(4)
  if op==0:
   lines+=['text.append(t,"a")'];val+="a"
  elif op==1:
   lines+=['t=text.new("reset")'];val="reset"
  elif op==2:
   lines+=['t=move(t)']
  else:
   lines+=['if true {','let clone=text.clone(t)','assert(text.live()==2)','let moved=move(clone)','assert(text.equals(moved,"'+val+'"))','}']
  lines+=['assert(text.live()==1)','assert(text.equals(t,"'+val+'"))']
 lines+=['text.print(t)']
 test("\n".join(lines),val+"\n")
# Unicode scalar indexing, dynamic-to-dynamic operations, and bounded copies.
test("""var t=text.new("a🌊é漢")
assert(text.find(t,"🌊é")==1)
assert(text.find(t,"漢")==3)
assert(text.find(t,"")==0)
assert(text.find(t,"no")==-1)
assert(text.contains(t,"é漢"))
assert(!text.contains(t,"xyz"))
let a=text.slice(t,1,3)
assert(text.equals(a,"🌊é"))
assert(text.bytes(a)==6)
let empty=text.slice(t,4,4)
assert(text.bytes(empty)==0)
let c=text.concat(a,t)
assert(text.equals(c,"🌊éa🌊é漢"))
text.append_text(t,a)
assert(text.equals(t,"a🌊é漢🌊é"))
assert(text.equals(a,"🌊é"))
text.append_text(t,t)
assert(text.chars(t)==12)
let r=text.replace(t,"🌊é","!")
assert(text.equals(r,"a!漢!a!漢!"))
assert(text.live()==5)
text.print(r)""","a!漢!a!漢!\n")
test("""let t=text.new("a🌊")
let rep=text.replace(t,"","-")
assert(text.equals(rep,"-a-🌊-"))
let no=text.replace(t,"x","z")
assert(text.equals(no,"a🌊"))
let del=text.replace(t,"🌊","")
text.print(del)""","a\n")
test("""var t=text.new("a")
let x=text.new("🌊")
borrow mut t as r {
    borrow x as s {
      text.append_text(r,s)
      let both=text.concat(r,s)
      text.print(both)
    }
}
assert(text.live()==2)
text.print(t)""","a🌊🌊\na🌊\n")
test("""fn f(a:Text,b:Text)->Text {
  return text.concat(a,b)
}
let t=f(text.new("a"),text.new("b"))
assert(text.live()==1)
text.print(t)""","ab\n")
test("""for i in 0..3000 {
    let a=text.new("hello 🌊")
    let b=text.replace(a,"hello","hi")
    let c=text.slice(b,3,4)
    assert(text.equals(c,"🌊"))
}
assert(text.live()==0)
print("ok")""","ok\n")
for start,end in [(-1,0),(2,1),(0,4),(9223372036854775807,9223372036854775807)]:
 test(f'let t=text.new("a🌊")\nlet part=text.slice(t,{start},{end})',trap="Text slice out of bounds")
for code,err in [
 ('let t=text.new("x")\nlet a=text.concat(t,"y")','TERN-E0211'),
 ('let t=text.new("x")\nlet a=text.concat(t,text.new("y"))','TERN-E0211'),
 ('let t=text.new("x")\nlet a=move(t)\nlet b=text.concat(a,t)','TERN-E0212'),
 ('let t=text.new("x")\nlet a=text.slice(t,0,1)\ntext.slice(a,0,1)','TERN-E0212'),
 ('let t=text.new("x")\ntext.append_text(t,t)','TERN-E0206'),
 ('var t=text.new("x")\nborrow t as r {text.append_text(r,r)}','TERN-E0206'),
 ('fn consume(t:Text)->Int=text.chars(t)\nlet t=text.new("x")\nlet a=text.slice(t,0,consume(move(t)))','TERN-E0212'),
 ('fn consume(t:Text)->String="x"\nlet t=text.new("x")\nassert(text.contains(t,consume(move(t))))','TERN-E0212'),
]:test(code,error=err)
test('var t=text.new("x")\nfor i in 0..20 {text.append_text(t,t)}\ntext.append_text(t,t)',trap="Text size limit exceeded")
test('var t=text.new("x")\nfor i in 0..20 {text.append_text(t,t)}\nlet c=text.concat(t,t)',trap="Text payload budget exceeded")
test('var t=text.new("x")\nfor i in 0..20 {text.append_text(t,t)}\nlet c=text.replace(t,"x","xx")',trap="Text payload budget exceeded")
test('var t=text.new("x")\ntext.append_text(t,t)',expect='{"warnings":[]}\n',args=["lint","--format","json"])
print(f"{count} native Text and compile-time rejection tests passed")
