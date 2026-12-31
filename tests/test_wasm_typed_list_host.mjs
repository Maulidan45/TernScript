import assert from "node:assert/strict";
import {instantiateTern} from "../targets/wasm/tern-host.mjs";
const u=n=>{const a=[];do{const b=n&127;n>>>=7;a.push(b|(n?128:0))}while(n);return a};
const signed=n=>{n=BigInt(n);const a=[];for(;;){const b=Number(n&127n);n>>=7n;const done=(n===0n&&!(b&64))||(n===-1n&&!!(b&64));a.push(b|(done?0:128));if(done)return a}};
const v=a=>[...u(a.length),...a.flat()],str=s=>v([...new TextEncoder().encode(s)]),section=(i,b)=>[i,...u(b.length),...b],type=(a,r)=>[0x60,...v(a),...v(r)],imp=(n,t)=>[...str("env"),...str(n),0,...u(t)],exp=(n,k,i)=>[...str(n),k,...u(i)];
const i64=0x7e,i32=0x7f,I=n=>[0x42,...signed(n)],L=n=>[0x20,n],S=n=>[0x21,n],C=n=>[0x10,...u(n)];
function moduleBytes(code){
 const types=[type([i64],[i64]),type([i64,i64],[i64]),type([i64,i64,i64],[i64]),type([i64,i64,i64],[]),type([i64,i64,i64,i64],[]),type([i64,i64],[]),type([i64],[]),type([],[i32])];
 // 0 new,1 clone,2 get,3 push,4 set,5 drop,6 old len,7 old drop,8 typed len
 const imports=[["tern_list_typed_list",0],["tern_list_typed_clone",1],["tern_list_typed_get",2],["tern_list_typed_push",3],["tern_list_typed_set",4],["tern_list_typed_drop",5],["tern_list_len",0],["tern_list_drop",6],["tern_list_typed_len",1]];
 const body=[1,2,i64,...code,0x41,0,0x0b];
 return new Uint8Array([0,0x61,0x73,0x6d,1,0,0,0,...section(1,v(types)),...section(2,v(imports.map(([n,t])=>imp(n,t)))),...section(3,v([7])),...section(5,v([[0,1]])),...section(7,v([exp("tern_main",0,9),exp("memory",2,0)])),...section(10,v([[...u(body.length),...body]]))]);
}
const f=[...I(1),...C(0),...S(0)],b=[...I(2),...C(0),...S(1)];
const eq=n=>[...I(n),0x52,0x04,0x40,0x00,0x0b];
const dropF=[...I(1),...L(0),...C(5)],dropB=[...I(2),...L(1),...C(5)];
const nan=0x7ff8000000000011n,min=-9223372036854775808n;
let app=await instantiateTern(moduleBytes([...f,...b,...I(1),...L(0),...I(min),...C(3),...I(1),...L(0),...I(nan),...C(3),...I(1),...L(0),...I(0),...C(2),...eq(min),...I(1),...L(0),...I(1),...C(2),...eq(nan),...I(2),...L(1),...I(1),...C(3),...I(2),...L(1),...I(0),...C(2),...eq(1),...dropF,...dropB]),()=>{});
assert.equal(app.run(),0);app.dispose();let count=1;
for(const [code,pattern] of [
 [[...I(3),...C(0),0x1a],/invalid List element kind/],
 [[...f,...L(0),...C(6),0x1a],/element kind mismatch/],
 [[...f,...L(0),...C(7)],/element kind mismatch/],
 [[...b,...I(2),...L(1),...I(2),...C(3)],/invalid Bool list word/],
 [[...b,...I(2),...L(1),...I(1),...C(3),...I(2),...L(1),...I(0),...I(-1),...C(4)],/invalid Bool list word/],
 [[...f,...I(2),...L(0),...C(8),0x1a],/element kind mismatch/],
 [[...b,...I(1),...L(1),...C(1),0x1a],/element kind mismatch/],
 [[...f,...I(2),...L(0),...C(5)],/element kind mismatch/],
 [[...f,...dropF,...I(1),...L(0),...C(8),0x1a],/invalid or released/],
 [[...I(9),...I(0),...C(5)],/invalid List element kind/],
]){
 app=await instantiateTern(moduleBytes(code),()=>{});
 assert.throws(()=>app.run(),pattern);count++;
 assert.throws(()=>app.run(),/disposed/);count++;
}
console.log(`${count} typed Wasm List ABI checks passed: Float bit preservation, Bool word validation, wrong kind/old wrapper/stale rejection and disposal.`);
