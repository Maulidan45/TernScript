import assert from "node:assert/strict";
import {instantiateTern} from "../targets/wasm/tern-host.mjs";
const u=n=>{let a=[];do{let b=n&127;n>>>=7;a.push(b|(n?128:0))}while(n);return a},
 v=a=>[...u(a.length),...a.flat()],
 str=s=>v([...new TextEncoder().encode(s)]),
 section=(id,bytes)=>[id,...u(bytes.length),...bytes],
 type=(args,results)=>[0x60,...v(args),...v(results)],
 imp=(name,t)=>[...str("env"),...str(name),0,...u(t)],
 exp=(name,kind,index)=>[...str(name),kind,...u(index)];
const i32=0x7f,i64=0x7e;
function wasm(code,data=[0x61,0]){
 // import indexes: new=0, drop=1, bytes=2, live=3; main=4, memory=0.
 const body=[0x01,0x01,i64,...code,0x41,0,0x0b];
 return new Uint8Array([0,0x61,0x73,0x6d,1,0,0,0,
  ...section(1,v([type([i32],[i64]),type([i64],[]),type([i64],[i64]),type([],[i64]),type([],[i32])])),
  ...section(2,v([imp("tern_text_new",0),imp("tern_text_drop",1),imp("tern_text_bytes",2),imp("tern_text_live",3)])),
  ...section(3,v([4])),
  ...section(5,v([[0,1]])),
  ...section(7,v([exp("tern_main",0,4),exp("memory",2,0)])),
  ...section(10,v([[...u(body.length),...body]])),
  ...section(11,v([[0,0x41,0,0x0b,...v(data)]]))
 ]);
}
const create=[0x41,0,0x10,0,0x21,0],drop=[0x20,0,0x10,1],read=[0x20,0,0x10,2,0x1a];
let app=await instantiateTern(wasm([...create,...read,...drop,0x42,0,0x10,1]),()=>{});
assert.equal(app.run(),0);app.dispose();
for(const [code,data,pattern] of [
 [[...create,...drop,...read],undefined,/invalid or released/],
 [[...create,...drop,...drop],undefined,/invalid or released/],
 [[...create],undefined,/escaped invocation/],
 [[0x42,1,0x10,2,0x1a],undefined,/invalid or released/],
 [[...create,...drop],[0xff,0],/invalid or oversized static UTF-8/],
 [[0x41,0x7f,0x10,0,0x1a],undefined,/invalid or oversized static UTF-8/],
]){
 app=await instantiateTern(wasm(code,data),()=>{});
 assert.throws(()=>app.run(),pattern);assert.throws(()=>app.run(),/disposed/);
}
console.log("Host independently rejected forged/stale/double-dropped handles, escaped owner, invalid UTF-8 and out-of-bounds pointers; zero sentinel accepted.");
