import assert from "node:assert/strict"
import {instantiateTern} from "../targets/wasm/tern-host.mjs"
const u=n=>{const a=[];do{const b=n&127;n>>>=7;a.push(b|(n?128:0))}while(n);return a}
const signed=n=>{n=BigInt(n);const a=[];for(;;){const b=Number(n&127n);n>>=7n;const done=(n===0n&&!(b&64))||(n===-1n&&!!(b&64));a.push(b|(done?0:128));if(done)return a}}
const v=a=>[...u(a.length),...a.flat()],str=s=>v([...new TextEncoder().encode(s)]),section=(i,b)=>[i,...u(b.length),...b],type=(a,r)=>[0x60,...v(a),...v(r)],imp=(n,t)=>[...str("env"),...str(n),0,...u(t)],exp=(n,k,i)=>[...str(n),k,...u(i)]
const i64=0x7e,i32=0x7f,f64=0x7c,I=n=>[0x42,...signed(n)],P=n=>[0x41,...signed(n)],L=n=>[0x20,n],S=n=>[0x21,n],C=n=>[0x10,...u(n)]
const F=n=>{const d=new DataView(new ArrayBuffer(8));d.setFloat64(0,n,true);return [0x44,...new Uint8Array(d.buffer)]}
const equal=(constant,op)=>[...constant,op,0x04,0x40,0x00,0x0b]
const data=(offset,s)=>[0,...P(offset),0x0b,...v([...new TextEncoder().encode(s),0])]
const types=[
 type([i32],[i64]),type([i64],[]),type([i64],[i32]),type([i64,i32],[i32]),
 type([i64,i32],[i64]),type([i64,i32],[f64]),type([i64],[i64]),type([],[i64]),
 type([],[i32]),type([i64,i64],[i32]),type([i32],[i32]),type([i64,i32,i32],[i32]),type([i64,f64],[i32])
]
// Duplicate import names with deliberately incorrect wasm signatures exercise the host ABI.
const imports=[
 ["tern_text_new",0],["tern_text_drop",1],["tern_json_valid",2],["tern_json_exists",3],
 ["tern_json_get_int",4],["tern_json_get_float",5],["tern_json_get_text",4],["tern_json_quote",6],
 ["tern_text_equals",3],["tern_text_live",7],["tern_json_valid",8],["tern_json_exists",9],
 ["tern_json_valid",10],["tern_json_exists",11],["tern_json_exists",12]
]
function moduleBytes(code,extra=[]){
 const body=[1,2,i64,...code,0x41,0,0x0b]
 const segments=[data(0,'{"x":9223372036854775807,"s":"hi","f":1.25}'),data(64,"/x"),data(80,"/s"),data(96,"/f"),data(112,"hi"),data(128,"/missing"),data(160,"{bad"),data(180,"/"),data(200,'"\\u0000"'),data(224,""),...extra]
 return new Uint8Array([0,0x61,0x73,0x6d,1,0,0,0,
  ...section(1,v(types)),...section(2,v(imports.map(([n,t])=>imp(n,t)))),
  ...section(3,v([8])),...section(5,v([[0,1]])),
  ...section(7,v([exp("tern_main",0,imports.length),exp("memory",2,0)])),
  ...section(10,v([[...u(body.length),...body]])),...section(11,v(segments))])
}
const doc=[...P(0),...C(0),...S(0)],drop=[...L(0),...C(1)]
let count=0
let app=await instantiateTern(moduleBytes([
 ...doc,...L(0),...C(2),...equal(P(1),0x47),
 ...L(0),...P(64),...C(4),...equal(I(9223372036854775807n),0x52),
 ...L(0),...P(96),...C(5),...equal(F(1.25),0x62),
 ...L(0),...P(128),...C(3),...equal(P(0),0x47),
 ...L(0),...P(80),...C(6),...S(1),...L(1),...P(112),...C(8),...equal(P(1),0x47),
 ...L(1),...C(1),...drop,...C(9),...equal(I(0),0x52),
 ...P(160),...C(0),...S(0),...L(0),...C(2),...equal(P(0),0x47),...drop
]),()=>{})
assert.equal(app.run(),0);app.dispose();count++
for(const [code,pattern] of [
 [[...I(1),...C(2),0x1a],/invalid or released Text handle/],
 [[...I(-1),...C(2),0x1a],/invalid or released Text handle/],
 [[...doc,...drop,...L(0),...C(2),0x1a],/invalid or released Text handle/],
 [[...C(10),0x1a],/TERN-R0505/],
 [[...doc,...L(0),...I(64),...C(11),0x1a],/TERN-R0505/],
 [[...P(1),...C(12),0x1a],/invalid or released Text handle/],
 [[...doc,...L(0),...P(64),...P(0),...C(13),0x1a],/TERN-R0505/],
 [[...doc,...L(0),...F(64.5),...C(14),0x1a],/TERN-R0505/],
 [[...doc,...L(0),...P(-1),...C(3),0x1a],/TERN-R0505/],
 [[...doc,...L(0),...P(65536),...C(3),0x1a],/TERN-R0505/],
 [[...doc,...L(0),...P(128),...C(4),0x1a],/TERN-R0505/],
 [[...P(200),...C(0),...S(0),...L(0),...P(224),...C(6),0x1a],/TERN-R0505/],
 [[...doc,...L(0),...P(80),...C(6),0x1a,...drop],/Text owner escaped invocation/],
]){
 app=await instantiateTern(moduleBytes(code),()=>{})
 assert.throws(()=>app.run(),pattern);count++
 assert.throws(()=>app.run(),/disposed/);count++
}
console.log(`PASS ${count} forged Wasm JSON ABI checks (valid false vs stale, exact i64/f64, invalid arity/pointer/type, escaped owner and disposed instance)`)
