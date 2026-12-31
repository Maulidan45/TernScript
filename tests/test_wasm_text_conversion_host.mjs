import assert from "node:assert/strict"
import {instantiateTern} from "../targets/wasm/tern-host.mjs"

const u=n=>{const a=[];do{const b=n&127;n>>>=7;a.push(b|(n?128:0))}while(n);return a}
const signed=n=>{n=BigInt(n);const a=[];for(;;){const b=Number(n&127n);n>>=7n;const done=(n===0n&&!(b&64))||(n===-1n&&!!(b&64));a.push(b|(done?0:128));if(done)return a}}
const v=a=>[...u(a.length),...a.flat()],str=s=>v([...new TextEncoder().encode(s)]),section=(i,b)=>[i,...u(b.length),...b],type=(a,r)=>[0x60,...v(a),...v(r)],imp=(n,t)=>[...str("env"),...str(n),0,...u(t)],exp=(n,k,i)=>[...str(n),k,...u(i)]
const i64=0x7e,i32=0x7f,f64=0x7c,I=n=>[0x42,...signed(n)],P=n=>[0x41,...signed(n)],L=n=>[0x20,n],S=n=>[0x21,n],C=n=>[0x10,...u(n)]
const F=n=>{const d=new DataView(new ArrayBuffer(8));d.setFloat64(0,n,true);return [0x44,...new Uint8Array(d.buffer)]}
const eq64=n=>[...I(n),0x52,0x04,0x40,0x00,0x0b],eq32=n=>[...P(n),0x47,0x04,0x40,0x00,0x0b]
const data=(offset,s)=>[0,...P(offset),0x0b,...v([...new TextEncoder().encode(s),0])]
const types=[
 type([i32],[i64]),type([i64],[]),type([i64],[i64]),type([i64,i32],[i32]),
 type([],[i64]),type([i64,i64],[i64]),type([f64],[i64]),type([],[i32])
]
const imports=[
 ["tern_text_new",0],["tern_text_drop",1],["tern_text_from_int",2],["tern_text_from_bool",2],
 ["tern_text_parse_int_valid",2],["tern_text_parse_int_value",2],["tern_text_parse_bool_word",2],
 ["tern_text_trim",2],["tern_text_equals",3],["tern_text_live",4],
 ["tern_text_from_int",4],["tern_text_from_bool",0],["tern_text_parse_int_valid",0],
 ["tern_text_parse_bool_word",5],["tern_text_trim",4],["tern_text_from_int",6],
]
function moduleBytes(code){
 const body=[1,2,i64,...code,0x41,0,0x0b]
 const segments=[data(0,"-9223372036854775808"),data(32,"-0"),data(48,"true"),data(64,"false"),data(80," \ttrue\r\n "),data(112,"9223372036854775808"),data(144,"42")]
 return new Uint8Array([0,0x61,0x73,0x6d,1,0,0,0,
  ...section(1,v(types)),...section(2,v(imports.map(([n,t])=>imp(n,t)))),
  ...section(3,v([7])),...section(5,v([[0,1]])),
  ...section(7,v([exp("tern_main",0,imports.length),exp("memory",2,0)])),
  ...section(10,v([[...u(body.length),...body]])),...section(11,v(segments))])
}
const drop=[...L(0),...C(1)]
const owner=(ptr)=>[...P(ptr),...C(0),...S(0)]
let count=0
const app=await instantiateTern(moduleBytes([
 ...I(-9223372036854775808n),...C(2),...S(0),...L(0),...P(0),...C(8),...eq32(1),
 ...L(0),...C(4),...eq64(1),...L(0),...C(5),...eq64(-9223372036854775808n),...drop,
 ...owner(32),...L(0),...C(4),...eq64(0),...L(0),...C(5),...eq64(0),...drop,
 ...owner(112),...L(0),...C(4),...eq64(0),...L(0),...C(5),...eq64(0),...drop,
 ...I(1),...C(3),...S(0),...L(0),...P(48),...C(8),...eq32(1),...L(0),...C(6),...eq64(1),...drop,
 ...I(0),...C(3),...S(0),...L(0),...P(64),...C(8),...eq32(1),...L(0),...C(6),...eq64(0),...drop,
 ...owner(80),...L(0),...C(6),...eq64(2),...L(0),...C(7),...S(1),...L(1),...C(6),...eq64(1),...L(1),...C(1),...drop,
 ...C(9),...eq64(0)
]),()=>{})
assert.equal(app.run(),0);app.dispose();count++
for(const code of [
 [...I(2),...C(3),0x1a],
 [...I(-1),...C(3),0x1a],
 [...I(0),...C(4),0x1a],
 [...I(-1),...C(5),0x1a],
 [...owner(144),...drop,...L(0),...C(5),0x1a],
 [...I(999),...C(6),0x1a],
 [...I(0),...C(7),0x1a],
 [...C(10),0x1a],
 [...P(1),...C(11),0x1a],
 [...P(0),...C(12),0x1a],
 [...owner(48),...L(0),...I(1),...C(13),0x1a],
 [...C(14),0x1a],
 [...F(3),...C(15),0x1a],
 [...I(42),...C(2),0x1a],
]){
 const bad=await instantiateTern(moduleBytes(code),()=>{})
 assert.throws(()=>bad.run(),/TERN-R0501/);count++
 assert.throws(()=>bad.run(),/disposed/);count++
}
console.log(`PASS ${count} forged Wasm Text conversion ABI, exact signed64, invalid type/arity/stale handle and disposal checks`)
