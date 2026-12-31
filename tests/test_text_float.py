#!/usr/bin/env python3
"""Finite strict decimal Text to Option<Float>, actual native and Wasm parity."""
import json,os,pathlib,random,subprocess,tempfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get('TERN_TEST_CLI',ROOT/'target/release/ternscript')).resolve();checks=0
def check(ok,detail=None):
 global checks
 assert ok,detail
 checks+=1
def lit(v):return json.dumps(v,ensure_ascii=False)
with tempfile.TemporaryDirectory(prefix='tern-float-text-') as d:
 p=pathlib.Path(d);src=p/'main.tern';native=p/'native';wasm=p/'app.wasm'
 setup='''use std.text
fn expect(s:String,v:Float){let t=text.new(s)
 match text.parse_float(t){Some(n)=>assert(n==v)\nNone=>assert(false)}
 assert(text.equals(t,s))}
fn invalid(s:String){let t=text.new(s)
 match text.parse_float(t){Some(n)=>assert(false)\nNone=>assert(true)}}
'''
 valid=[('0',0.0),('-0',-0.0),('1.25',1.25),('-12.5',-12.5),('3e2',300.0),('1E-3',.001),('-0.0e10',-0.0),('1e+2',100.0),('9007199254740993',9007199254740992.0),('0.1',0.1)]
 rng=random.Random(755);valid += [(f'{n/1000:.3f}',float(f'{n/1000:.3f}')) for n in (rng.randint(-10000000,10000000) for _ in range(80))]
 invalid=['','+1','00','01','-01','1.','.1','-.1','1e','1e+','1.0e-',' 1','1 ','1\n','1\r','1\r\n','NaN','nan','Infinity','inf','-Inf','0x1','1_000','１２','١٢','🌊','\u00a01','1\u00a0','1e309','1e-999','-1e-999','1'*129,'1.2.3','--1','1e+2e3']
 code=setup+'\n'.join(f'expect({lit(s)},{repr(n)})' for s,n in valid)+'\n'+'\n'.join(f'invalid({lit(s)})' for s in invalid)+'\n'
 code+='''let neg=text.new("-0.000e10")
match text.parse_float(neg){Some(v)=>assert(1.0/v<0.0)\nNone=>assert(false)}
let pos=text.new("0.0")
match text.parse_float(pos){Some(v)=>assert(1.0/v>0.0)\nNone=>assert(false)}
let tiny=text.new("5e-324")
match text.parse_float(tiny){Some(v)=>assert(v>0.0 && v<0.0000000001)\nNone=>assert(false)}
borrow pos as r{match text.parse_float(r){Some(v)=>assert(v==0.0)\nNone=>assert(false)}}
assert(text.live()==3)\nprint("ok")\n'''
 src.write_text(code)
 for profile in ('debug','release','size'):
  for target,out in [('native',native),('wasm',wasm)]:
   r=subprocess.run([CLI,'build',src,'--target',target,'--profile',profile,'-o',out],capture_output=True,text=True,timeout=60);check(r.returncode==0,(target,profile,r.stderr))
   args=[native] if target=='native' else ['node',ROOT/'targets/wasm/run.mjs',wasm]
   r=subprocess.run(args,capture_output=True,text=True,timeout=45);check(r.returncode==0 and r.stdout=='ok\n',(target,profile,r.stdout,r.stderr))
 for bad in ('let x=text.parse_float("42")','let v=text.new("42")\nlet x:Int=text.parse_float(v)','let t=text.new("1.2")\nlet u=move(t)\nlet x=text.parse_float(t)'):
  src.write_text('use std.text\n'+bad)
  for target in ('native','wasm'):
   r=subprocess.run([CLI,'check',src,'--target',target],capture_output=True,text=True,timeout=15);check(r.returncode!=0 and 'TERN-E' in r.stderr+r.stdout,(bad,target,r))
print(f'PASS {checks} native/Wasm build/run/denial operations, {len(valid)} finite input values and {len(invalid)} invalid inputs per profile, negative zero/subnormal/loan checks.')
