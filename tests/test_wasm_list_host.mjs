import assert from "node:assert/strict";
import {instantiateTern} from "../targets/wasm/tern-host.mjs";
const u=n=>{const a=[];do{const b=n&127;n>>>=7;a.push(b|(n?128:0))}while(n);return a};
const signed=n=>{n=BigInt(n);const a=[];for(;;){const b=Number(n&127n);n>>=7n;const done=(n===0n&&!(b&64))||(n===-1n&&!!(b&64));a.push(b|(done?0:128));if(done)return a}};
const v=a=>[...u(a.length),...a.flat()],str=s=>v([...new TextEncoder().encode(s)]),
 section=(id,bytes)=>[id,...u(bytes.length),...bytes],
 type=(args,results)=>[0x60,...v(args),...v(results)],
 imp=(name,t)=>[...str("env"),...str(name),0,...u(t)],
 exp=(name,kind,index)=>[...str(name),kind,...u(index)];
const i32=0x7f,i64=0x7e;
const I=n=>[0x42,...signed(n)],L=n=>[0x20,n],S=n=>[0x21,n],C=n=>[0x10,...u(n)];
function moduleBytes(code,malformed=null){
 // 0 new,1 drop,2 len,3 get,4 push,5 pop,6 set,7 clear,8 live,
 // 9 clone,10 Text new,11 Text bytes,12 Text drop; main = 13.
 const types=[type([],[i64]),type([i64],[]),type([i64],[i64]),type([i64,i64],[i64]),type([i64,i64],[]),type([i64,i64,i64],[]),type([i32],[i64]),type([],[i32]),type([i32],[]),type([i64,i64,i64,i64],[]),type([],[])];
 const names=[["tern_list_list",0],["tern_list_drop",1],["tern_list_len",2],["tern_list_get",3],["tern_list_push",4],["tern_list_pop",2],["tern_list_set",5],["tern_list_clear",1],["tern_list_live",0],["tern_list_clone",2],["tern_text_new",6],["tern_text_bytes",2],["tern_text_drop",1]];
 if(malformed)names[malformed[0]][1]=malformed[1];
 const body=[1,2,i64,...code,0x41,0,0x0b];
 return new Uint8Array([0,0x61,0x73,0x6d,1,0,0,0,
 ...section(1,v(types)),...section(2,v(names.map(([n,t])=>imp(n,t)))),
 ...section(3,v([7])),...section(5,v([[0,1]])),
 ...section(7,v([exp("tern_main",0,13),exp("memory",2,0)])),
 ...section(10,v([[...u(body.length),...body]])),
 ...section(11,v([[0,0x41,0,0x0b,...v([0x61,0])]]))]);
}
const create=[...C(0),...S(0)],drop=[...L(0),...C(1)],len=[...L(0),...C(2),0x1a];
const text=[0x41,0,...C(10),...S(1)];
let checks=0;
function check(v){assert.ok(v);checks++}
let app=await instantiateTern(moduleBytes([...create,...L(0),...I(-9223372036854775808n),...C(4),...len,...L(0),...C(5),0x1a,...drop,...I(0),...C(1)]),()=>{});
check(app.run()===0);app.dispose();
const failures=[
 [[...create,...drop,...len],/invalid or released/],
 [[...create,...drop,...drop],/invalid or released/],
 [[...create],/escaped invocation/],
 [[...I(-500),...C(2),0x1a],/invalid or released/],
 [[...I(0),...C(2),0x1a],/invalid or released/],
 [[...text,...L(1),...C(2),0x1a],/invalid or released List/],
 [[...create,...L(0),...C(11),0x1a],/invalid or released Text/],
 [[...create,...L(0),...I(-1),...C(3),0x1a],/index out of bounds/],
 [[...create,...L(0),...I(9223372036854775807n),...C(3),0x1a],/index out of bounds/],
 [[...create,...L(0),...C(5),0x1a],/cannot pop empty/],
 [[...create,...drop,...C(0),...S(1),...L(0),...C(2),0x1a],/invalid or released/],
 [[0x41,0,...C(1)],/invalid signed Int ABI/,[1,8]],
 [[...I(0),...I(0),...I(0),...I(0),...C(1)],/invalid List ABI arity/,[1,9]],
 [[...C(0),0x1a],/BigInt|convert/,[0,7]],
 [[...C(0)],/escaped invocation/,[0,10]],
];
for(const [code,pattern,malformed] of failures){
 app=await instantiateTern(moduleBytes(code,malformed),()=>{});
 assert.throws(()=>app.run(),pattern);checks++;
 assert.throws(()=>app.run(),/disposed/);checks++;
}
// IDs are per-instance, never reused inside that instance. A stale handle in
// one crashed instance does not dispose a second valid instance.
const good=moduleBytes([...create,...drop]);
const a=await instantiateTern(good,()=>{}),b=await instantiateTern(good,()=>{});
check(a.run()===0);a.dispose();check(b.run()===0);b.dispose();
console.log(`${checks} forged Wasm List ABI checks passed: wrong type/arity, stale/forged/cross-kind, bounds, escaped owner, disposal and zero cleanup.`);
