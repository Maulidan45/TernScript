#!/usr/bin/env python3
"""Native/Wasm differential and independent arithmetic tests, no dependencies."""
import random, subprocess, tempfile, pathlib, os
ROOT = pathlib.Path(__file__).resolve().parents[1]
CLI = pathlib.Path(os.environ.get("TERN_CLI",ROOT/"target/release/ternscript")).resolve()
HOST = ROOT/"targets/wasm/run.mjs"
count=0
def run(args,success=True):
    r=subprocess.run(list(map(str,args)),capture_output=True,text=True,timeout=30)
    if success and r.returncode: raise AssertionError(f"{args}: {r.stderr}")
    return r
def test(source,expected,profile,trap=False):
    global count
    with tempfile.TemporaryDirectory() as d:
        p=pathlib.Path(d);src=p/"main.tern";src.write_text(source)
        wasm=p/"test.wasm"
        run([CLI,"build",src,"--target","wasm","--profile",profile,"-o",wasm])
        assert wasm.read_bytes().startswith(b"\0asm")
        w=run(["node",HOST,wasm],not trap)
        n=run([CLI,"run",src,"--profile",profile],not trap)
        if trap:
            assert n.returncode==70 and w.returncode!=0 and "TERN-R0001" in w.stderr and "TERN-R0001" in n.stderr,(n,w)
        else:
            assert w.stdout==n.stdout==expected,(w.stdout,n.stdout,expected)
        count+=1
rng=random.Random(42)
pairs=[(rng.randint(-10**8,10**8),rng.randint(-10**8,10**8)) for _ in range(32)]
pairs += [(0,-2**63),(-2**63,1),(2**63-1,1),(-3037000499,-3037000499),(-1,-9223372036854775807)]
source="fn mul(a:Int,b:Int)=a*b\n"+"\n".join(f"print(mul({a},{b}))" for a,b in pairs)
expected="".join(f"{a*b}\n" for a,b in pairs)
for profile in ("debug","release","size"):
    test(source,expected,profile)
    test("fn add(a,b)=a+b\nlet name=\"Dana\"\nprint(\"Hello {name}\")\nprint(add(4,5))\nprint(\"a\"!=\"b\")\nprint(false && 1/0==1)", "Hello Dana\n9\ntrue\nfalse\n",profile)
    for a,b in [(2**63-1,2),(-2**63,-1),(-2**63,2),(2,-2**63),(-3037000500,-3037000500)]:
        test(f"fn mul(a:Int,b:Int)=a*b\nprint(mul({a},{b}))","",profile,True)
    test("print(1/0)","",profile,True)
print(f"{count} native/Wasm differential cases passed (37 multiplication pairs per profile, 3 optimization profiles).")
# Additional value aggregates and record semantics across optimization profiles.
for profile in ("debug","release","size"):
    test('struct User {name:String,age:Int}\nfn f(u:User)->User{var v=u\nv.age=21\nreturn v}\nvar a=[1,2,3]\nlet b=a\na[1]=9\nfor n in a{print(n)}\nprint(b[1])\nlet u=User(age:20,name:"Dana")\nprint(f(u).age)\nprint(u.age)',"1\n9\n3\n2\n21\n20\n",profile)
    with tempfile.TemporaryDirectory() as d:
        p=pathlib.Path(d);src=p/"main.tern";wasm=p/"test.wasm"
        src.write_text("var a=[1,2]\na[-1]=4")
        run([CLI,"build",src,"--target","wasm","--profile",profile,"-o",wasm])
        w=run(["node",HOST,wasm],False);n=run([CLI,"run",src,"--profile",profile],False)
        assert n.returncode==71 and w.returncode!=0 and "TERN-R0002" in w.stderr
        count+=1
print(f"TOTAL {count} native/Wasm differential cases passed.")
for profile in ("debug","release","size"):
    test('fn divide(a:Int,b:Int)->Result<Int,String>{if b==0{return Err("bad")}\nreturn Ok(a/b)}\nfn find(x:Int)->Option<Int>{if x>0{return Some(x)}\nreturn None()}\nmatch divide(4,2){Ok(x)=>print(x)\nErr(e)=>print(e)}\nmatch divide(1,0){Err(e)=>print(e)\nOk(x)=>print(x)}\nmatch find(0){Some(x)=>print(x)\nNone=>print("missing")}\nmatch find(5){Some(x)=>print(x)\nNone=>print("missing")}',"2\nbad\nmissing\n5\n",profile)
print(f"TOTAL {count} native/Wasm differential cases passed including variants.")
for profile in ("debug","release","size"):
    test('fn pass(x:Owned<Int>)->Owned<Int>{return move(x)}\nvar a=own(1)\nborrow mut a as b {write(b,read(b)+6)}\nlet b=pass(move(a))\nprint(read(b))\na=own(9)\nborrow a as c {print(read(c))}',"7\n9\n",profile)
print(f"TOTAL {count} native/Wasm differential cases passed including affine cells.")
