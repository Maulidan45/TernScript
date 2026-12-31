#!/usr/bin/env python3
"""Actual native/Wasm canonical Text conversions, optional results, ownership and raw native ABI."""
import json,os,pathlib,random,subprocess,tempfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
checks=0
def check(ok,detail=None):
    global checks
    assert ok,detail
    checks+=1
def lit(s):return json.dumps(s,ensure_ascii=False)
def int_lit(n):return "-9223372036854775807-1" if n==-(2**63) else str(n)
with tempfile.TemporaryDirectory() as d:
    root=pathlib.Path(d);src=root/"main.tern";native=root/"native";wasm=root/"app.wasm"
    def both(code,want="ok\n",fault=None,profile="release",prefix=True):
        src.write_text(("use std.text\n" if prefix else "")+code)
        for target,out in [("native",native),("wasm",wasm)]:
            r=subprocess.run([CLI,"build",src,"--target",target,"--profile",profile,"-o",out],capture_output=True,text=True,timeout=60)
            check(r.returncode==0,(target,r.stderr))
        a=subprocess.run([native],capture_output=True,text=True,timeout=40)
        b=subprocess.run(["node",ROOT/"targets/wasm/run.mjs",wasm],capture_output=True,text=True,timeout=40)
        if fault:
            check(a.returncode==75 and fault in a.stderr,(a.stdout,a.stderr))
            check(b.returncode!=0 and fault in b.stderr,(b.stdout,b.stderr))
        else:
            check(a.returncode==b.returncode==0,(a.stderr,b.stderr))
            check(a.stdout==b.stdout==want,(a.stdout,b.stdout))
    setup='''fn roundtrip(n:Int,expected:String) {
        let t=text.from_int(n)
        assert(text.equals(t,expected))
        match text.parse_int(t) {
            Some(x)=>assert(x==n)
           
        None=>assert(false)
        }
    }
    fn invalid(s:String) {
        let t=text.new(s)
        match text.parse_int(t) {
            Some(x)=>assert(false)
           
        None=>{}
        }
    }
    fn bool_value(b:Bool,expected:String) {
        let t=text.from_bool(b)
        assert(text.equals(t,expected))
        match text.parse_bool(t) {
            Some(x)=>assert(x==b)
           
        None=>assert(false)
        }
    }
    fn invalid_bool(s:String) {
        let t=text.new(s)
        match text.parse_bool(t) {
            Some(x)=>assert(false)
           
        None=>{}
        }
    }
'''
    numbers=[-(2**63),-(2**63)+1,2**63-1,2**63-2,-9007199254740993,9007199254740993,-9007199254740992,9007199254740992,-100,-10,-1,0,1,9,10,100]
    rng=random.Random(7131)
    numbers += [rng.randrange(-(2**63),2**63) for _ in range(140)]
    invalid=["","-","+","+1"," 1","1 ","1\n","\t1","-0","00","01","-01","-00","1.0","1e3","0x10","1_000","１２","١٢","−2","9223372036854775808","92233720368547758070","-9223372036854775809","-92233720368547758080","9"*20,"9"*21,"--1","1\r","1\r\n","false","🌊","\u00a01","1\u00a0","0.0","1e0"]
    bool_invalid=["","TRUE","False"," false","false ","false\n","0","1","yes","no","truefalse","🌊","tru","false\t"]
    code=setup+"\n".join(f'roundtrip({int_lit(n)},{lit(str(n))})' for n in numbers)+"\n"
    code+="\n".join(f'invalid({lit(s)})' for s in invalid)+"\n"
    code+='bool_value(true,"true")\nbool_value(false,"false")\n'
    code+="\n".join(f'invalid_bool({lit(s)})' for s in bool_invalid)+"\n"
    code+=r'''assert(text.live()==0)
    fn nested(arg:Int)->Option<Int> {
        let text_arg=text.from_int(arg+1)
        return text.parse_int(text_arg)
    }
    match nested(40) {Some(n)=>assert(n==41)
        None=>assert(false)}
    var t=text.new(" \t42\r\n ")
    let clean=text.trim(t)
    assert(text.equals(clean,"42"))
    assert(text.equals(t," \t42\r\n "))
    borrow clean as loan {
        match text.parse_int(loan) {Some(n)=>assert(n==42)
        None=>assert(false)}
    }
    borrow mut t as loan {
        let copy=text.trim(loan)
        assert(text.equals(copy,"42"))
        text.append(loan,"x")
    }
    assert(text.equals(clean,"42"))
    let empty=text.new(" \r\n\t ")
    let cleaned=text.trim(empty)
    assert(text.bytes(cleaned)==0)
    let unicode=text.new(" 🌊 ")
    let untrim=text.trim(unicode)
    assert(text.equals(untrim," 🌊 "))
    assert(text.live()==6)
    fn repeat() {
        for i in 0..1500 {
            let a=text.from_int(i)
            let b=text.from_bool(i>0)
            match text.parse_int(a) {Some(n)=>assert(n==i)
        None=>assert(false)}
            match text.parse_bool(b) {Some(n)=>assert(n==(i>0))
        None=>assert(false)}
        }
    }
    repeat()
    assert(text.live()==6)
    print("ok")
    '''
    for profile in ["debug","release","size"]:both(code,profile=profile)
    # Large input is not accidentally accepted and trim allocates independent text.
    both('''var t=text.new("9")
    for i in 0..20 {text.append_text(t,t)}
    match text.parse_int(t) {Some(n)=>assert(false)
        None=>{}}
    match text.parse_bool(t) {Some(n)=>assert(false)
        None=>{}}
    let q=text.trim(t)
    assert(text.bytes(q)==1048576)
    assert(text.live()==2)
    print("ok")''')
    # Check optional returned type can be used in JSON and numeric route ABI;
    # beginner example revalidates the exact comparison shown to Dana.
    both((ROOT/"examples/beginner/main.tern").read_text(),prefix=False,want="45000\n40000\nTotal belanja: Rp40000\n42\nMasukan bukan bilangan bulat\n")
    for bad in [
        'let t=text.from_int(true)',
        'let t=text.from_bool(1)',
        'let t=text.from_int(1.0)',
        'let t=text.from_bool()',
        'let t=text.from_int(1,2)',
        'let t=text.parse_int("1")',
        'let t=text.parse_bool(text.new("true"))',
        'let t=text.trim("abc")',
        'let t=text.new("1")\nlet n:Int=text.parse_int(t)',
        'let t=text.new("true")\nlet n:Option<Int> = text.parse_bool(t)',
        'let t=text.new("1")\nlet u=move(t)\nlet n=text.parse_int(t)',
        'var t=text.new("1")\nborrow mut t as l {let n=text.parse_int(t)}',
        'let t=text.new("1")\nlet u=move(t)\nlet n=text.trim(t)',
    ]:
        src.write_text("use std.text\n"+bad)
        for target in ["native","wasm"]:
            r=subprocess.run([CLI,"check",src,"--target",target],capture_output=True,text=True,timeout=20)
            check(r.returncode!=0,(bad,target,r.stdout,r.stderr))
    # Scalar expressions evaluate exactly once even with a consumed Text arg.
    both('''fn once(t:Text)->Int {print("once")\nreturn text.bytes(t)}
    let t=text.new("abc")
    let x=text.from_int(once(move(t)))
    assert(text.equals(x,"3"))
    print("ok")''',want="once\nok\n")
    both('''fn keep(i:Int) {
        if i<=0 {return}
        let t=text.from_int(i)
        keep(i-1)
        assert(text.bytes(t)>0)
    }
    keep(1025)
    ''',fault="too many live Text owners")
    # Raw native ABI: correct conversion values and invalid handle/Bool words.
    c=root/"abi.c";h=root/"abi"
    c.write_text(r"""
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
extern int64_t tern_text_new(const char*);
extern int64_t tern_text_from_int(int64_t);
extern int64_t tern_text_from_bool(int64_t);
extern int64_t tern_text_parse_int_valid(int64_t);
extern int64_t tern_text_parse_int_value(int64_t);
extern int64_t tern_text_parse_bool_word(int64_t);
extern int64_t tern_text_trim(int64_t);
extern int32_t tern_text_equals(int64_t,const char*);
extern void tern_text_drop(int64_t);
extern int64_t tern_text_live(void);
int main(int argc,char** argv) {
 int mode=argc>1?atoi(argv[1]):0;
 if(mode==1){tern_text_from_bool(2);return 9;}
 if(mode==2){tern_text_from_bool(-1);return 9;}
 if(mode==3){tern_text_parse_int_valid(-1);return 9;}
 if(mode==4){int64_t h=tern_text_new("1");tern_text_drop(h);tern_text_parse_int_value(h);return 9;}
 if(mode==5){tern_text_parse_bool_word(0);return 9;}
 if(mode==6){tern_text_trim(999);return 9;}
 int64_t t=tern_text_from_int(INT64_MIN), b=tern_text_from_bool(1), inv=tern_text_new("-0"), spaces=tern_text_new(" \ttrue\n"), trimmed=tern_text_trim(spaces);
 if(!tern_text_equals(t,"-9223372036854775808") || tern_text_parse_int_valid(t)!=1 || tern_text_parse_int_value(t)!=INT64_MIN ||
    !tern_text_equals(b,"true") || tern_text_parse_bool_word(b)!=1 || tern_text_parse_int_valid(inv)!=0 || tern_text_parse_int_value(inv)!=0 ||
    tern_text_parse_bool_word(spaces)!=2 || tern_text_parse_bool_word(trimmed)!=1 || !tern_text_equals(spaces," \ttrue\n")) return 4;
 tern_text_drop(t);tern_text_drop(b);tern_text_drop(inv);tern_text_drop(spaces);tern_text_drop(trimmed);
 if(tern_text_live()!=0)return 5;puts("ok");return 0;
}
""")
    subprocess.run(["cc",c,CLI.parent/"libtern_text.a","-lpthread","-ldl","-lrt","-lm","-o",h],check=True)
    r=subprocess.run([h],capture_output=True,text=True);check(r.returncode==0 and r.stdout=="ok\n",r)
    for mode in range(1,7):
        r=subprocess.run([h,str(mode)],capture_output=True,text=True);check(r.returncode==75 and "TERN-R0501" in r.stderr,r)
print(f"PASS {checks} native/Wasm conversion checks; {len(numbers)} exact signed64 roundtrips, {len(invalid)} invalid Int, {len(bool_invalid)} invalid Bool cases across three profiles")
