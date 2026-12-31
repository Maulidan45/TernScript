#!/usr/bin/env python3
"""Actual compiled native/Wasm JSON parity on identical source and documents."""
import json
import math
import os
import pathlib
import random
import struct
import subprocess
import tempfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
checks=0
def check(ok,detail=None):
    global checks
    assert ok,detail
    checks+=1
def lit(s):
    return json.dumps(s,ensure_ascii=False)
prefix="use std.json\nuse std.text\n"
with tempfile.TemporaryDirectory() as temp:
    root=pathlib.Path(temp);src=root/"main.tern";wasm=root/"app.wasm";native=root/"app"
    def both(code,want=None,fault=None,profile="release"):
        src.write_text(prefix+code)
        r=subprocess.run([CLI,"build",src,"--profile",profile,"-o",native],capture_output=True,text=True,timeout=60)
        check(r.returncode==0,r.stderr)
        r=subprocess.run([CLI,"build",src,"--target","wasm","--profile",profile,"-o",wasm],capture_output=True,text=True,timeout=60)
        check(r.returncode==0,r.stderr)
        a=subprocess.run([native],stdin=subprocess.DEVNULL,capture_output=True,text=True,timeout=30)
        b=subprocess.run(["node",ROOT/"targets/wasm/run.mjs",wasm],capture_output=True,text=True,timeout=30)
        if fault:
            check(a.returncode==75 and fault in a.stderr,(a.stdout,a.stderr))
            check(b.returncode!=0 and fault in b.stderr,(b.stdout,b.stderr))
        else:
            check(a.returncode==0,(a.stdout,a.stderr))
            check(b.returncode==0,(b.stdout,b.stderr))
            if want is not None:
                check(a.stdout==b.stdout==want,(a.stdout,b.stdout))
        return a.stdout,b.stdout
    sample={"null":None,"active":True,"max":2**63-1,"min":-2**63,"fraction":1.25,"a/b":{"~":9},"01":5,"":6,"%2F":8,"a~1":11,"array":[7,False],"name":"Halo 🌊","__proto__":{"constructor":10}}
    code="let doc=text.new("+lit(json.dumps(sample,ensure_ascii=False))+")\n"+'''
assert(json.valid(doc))
assert(json.exists(doc,""))
assert(json.is_null(doc,"/null"))
assert(json.exists(doc,"/null"))
assert(!json.exists(doc,"/missing"))
assert(!json.exists(doc,"/null/x"))
assert(json.get_int(doc,"/max")==9223372036854775807)
assert(json.get_int(doc,"/min")==-9223372036854775807-1)
assert(json.get_float(doc,"/fraction")==1.25)
assert(json.get_bool(doc,"/active"))
assert(json.get_int(doc,"/a~1b/~0")==9)
assert(json.get_int(doc,"/01")==5)
assert(json.get_int(doc,"/")==6)
assert(json.get_int(doc,"/%2F")==8)
assert(json.get_int(doc,"/a~01")==11)
assert(json.get_int(doc,"/__proto__/constructor")==10)
assert(json.get_int(doc,"/array/0")==7)
assert(json.size(doc,"/array")==2)
assert(!json.exists(doc,"/array/2"))
assert(json.size(doc,"")==13)
borrow doc as loan {
    let t=json.get_text(loan,"/name")
    assert(text.equals(t,"Halo 🌊"))
    let q=json.quote(t)
    assert(json.valid(q))
    let r=json.get_text(q,"")
    assert(text.equals(r,"Halo 🌊"))
    assert(text.live()==4)
}
assert(text.live()==1)
for i in 0..1200 {
    let t=json.get_text(doc,"/name")
    assert(text.live()==2)
}
assert(text.live()==1)
print("ok")
'''
    for profile in ["debug","release","size"]:both(code,"ok\n",profile=profile)
    # All complete-document cases in one actual compiled program.
    cases=[("null",True),("true",True),("false",True),("0",True),("-0",True),("1.0",True),("1e0",True),('"x"',True),('{"a":1}',True),("[]",True),("{}",True),(' {"x":"\\u0000"} \n',True),('{"u":"\\ud83c\\udf0a"}',True),('"'+"x"*65534+'"',True),('"'+"x"*65535+'"',False),('"'+"é"*32767+'"',True),('"'+"é"*32768+'"',False)]
    for d in [""," ","NaN","Infinity","1e400","01","1 2","null trailing","[1,]",'{"a":1,}','{"a":1,"a":2}','{"a":1,"\\u0061":2}','{"ignored":{"x":1,"x":2},"wanted":1}','"\\x"','"\\ud800"','"\\udc00"','"line\nnext"']:
        cases.append((d,False))
    cases.extend([(x,True) for x in ["0e99999999999999999999","-0e99999999999999999999","1e-99999999999999999999","-1e-99999999999999999999"]])
    cases.extend([(x,False) for x in ["1e99999999999999999999","9"*400]])
    for n in [32,33]:cases.append(("["*n+"0"+"]"*n,n==32))
    for n in [128,129]:cases.append((json.dumps({f"k{i}":i for i in range(n)}),n==128))
    for n in [1024,1025]:cases.append((json.dumps([0]*n),n==1024))
    for n in [1015,1016]:cases.append((json.dumps([[0]*1024]*7+[[0]*n],separators=(",",":")),n==1015))
    body='fn v(doc:Text,want:Bool){assert(json.valid(doc)==want)}\n'
    body+="\n".join("v(text.new("+lit(x)+"),"+str(want).lower()+")" for x,want in cases)
    both(body+'\nassert(text.live()==0)\nprint("ok")',"ok\n")
    check(len(cases)==48,len(cases))
    # Decimal Float conversion: compare binary64 as decoded from actual native
    # %.17g and Wasm shortest outputs, and compare signs of both zero cases.
    rnd=random.Random(931)
    raw=["0","-0","0.0","-0.0","1e-324","-1e-324","5e-324","2.2250738585072014e-308","1.7976931348623157e308","9007199254740993","18446744073709551615","-9223372036854775809","0.1","1.00000000000000011102230246251565404236316680908203125","1e-100","-1.25e-5"]
    for _ in range(160):
        number=("-" if rnd.randrange(2) else "")+str(rnd.randrange(1,10))+"."+"".join(str(rnd.randrange(10)) for _ in range(rnd.randrange(1,26)))+"e"+str(rnd.randrange(-320,306))
        if math.isfinite(float(number)):raw.append(number)
    floats='fn f(doc:Text){let n=json.get_float(doc,"")\nprint(n)\nprint(n==0.0 && 1.0/n<0.0)}\n'
    floats+="\n".join("f(text.new("+lit(x)+"))" for x in raw)
    a,b=both(floats)
    a=a.splitlines();b=b.splitlines()
    check(len(a)==len(b)==2*len(raw))
    for i,value in enumerate(raw):
        expected=float(value)
        # JS String(-0) prints "0"; separate boolean retains the actual sign.
        zero_negative=expected==0 and math.copysign(1.0,expected)<0
        av=float(a[2*i]);bv=float(b[2*i])
        check(av==expected and bv==expected and a[2*i+1]==b[2*i+1]==str(zero_negative).lower(),(value,a[2*i:2*i+2],b[2*i:2*i+2],expected))
        if expected!=0:check(struct.pack(">d",av)==struct.pack(">d",bv)==struct.pack(">d",expected),value)
    # Pointer and strict failure matrix, including decoded null and overflow.
    for doc,path,op in [
        ('{"a":[1]}',"/a/01","exists"),('{"a":[1]}',"/a/-1","exists"),('{"a":[1]}',"/a/18446744073709551616","exists"),("{}", "/missing/~2","exists"),("{}", "x","exists"),("{}", "/~","exists"),("{}", "/x"*17,"exists"),("{}", "/"+"é"*128,"exists"),
        ('{"x":1,"x":2}',"/x","exists"),("null","","get_text"),('"\\u0000"',"","get_text"),('"true"',"","get_bool"),('"1"',"","get_float"),("1","/missing","is_null"),('"str"',"","size"),("1.0","","get_int"),("1e0","","get_int"),("-0","","get_int"),("9223372036854775808","","get_int"),("-9223372036854775809","","get_int"),
    ]:
        opcall="json."+op+"(doc,"+lit(path)+")"
        expr=("let v="+opcall+"\ntext.print(v)") if op=="get_text" else "print("+opcall+")"
        both("let doc=text.new("+lit(doc)+")\n"+expr,fault="TERN-R0505")
    # Quote control characters and literal HTML string. Bound input/output.
    value='quote " backslash \\ newline\n tab\t 🌊 <img src=x>'
    both("let doc=text.new("+lit(value)+")\nlet encoded=json.quote(doc)\nlet t=json.get_text(encoded,\"\")\nassert(text.equals(t,"+lit(value)+"))\ntext.print(encoded)",json.dumps(value,ensure_ascii=False)+"\n")
    both('var t=text.new("")\nfor i in 0..32768 {text.append(t,"\\n")}\nlet q=json.quote(t)',fault="TERN-R0505")
    # Cross-target compiler verifies native-only IO and FS remain unavailable.
    src.write_text('use std.io\nlet t=io.read_stdin()')
    (root/"ternscript.toml").write_text("[permissions]\nstdin_read=true\n")
    r=subprocess.run([CLI,"check",src,"--target","wasm"],capture_output=True,text=True)
    check(r.returncode!=0 and "TERN-E0402" in r.stderr)
    # Actual compiled JSON viewer with UI root grant and independent instances.
    ui=root/"json-ui.wasm"
    r=subprocess.run([CLI,"build",ROOT/"examples/json_ui/main.tern","--target","wasm","--profile","size","-o",ui],capture_output=True,text=True)
    check(r.returncode==0,r.stderr)
    r=subprocess.run(["node",ROOT/"tests/test_wasm_json_ui.mjs",ui],capture_output=True,text=True,timeout=20)
    check(r.returncode==0,(r.stdout,r.stderr));print(r.stdout.strip())
print(f"PASS {checks} native/Wasm JSON checks, {len(raw)} finite numeric conversion cases and {len(cases)} strict document cases")
