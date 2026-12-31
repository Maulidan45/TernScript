import assert from "node:assert/strict";
import {instantiateTern} from "../targets/wasm/tern-host.mjs";
const u=n=>{const a=[];do{const b=n&127;n>>>=7;a.push(b|(n?128:0))}while(n);return a},
 v=a=>[...u(a.length),...a.flat()],
 string=s=>v([...new TextEncoder().encode(s)]),
 section=(id,bytes)=>[id,...u(bytes.length),...bytes],
 type=(args,results)=>[0x60,...v(args),...v(results)],
 imp=(name,t)=>[...string("env"),...string(name),0,...u(t)],
 exp=(name,kind,index)=>[...string(name),kind,...u(index)],
 body=code=>{const b=[0,...code,0x0b];return [...u(b.length),...b]};
const i32=0x7f,i64=0x7e;
const ep={method:"GET",path:"/notes/{id}",status:200,requestBody:null,response:{type:"string"},pathParameters:{id:{type:"integer",minimum:0,maximum:9223372036854775807}}};
const schema={schemaVersion:3,sites:[{site:1,alias:"read",endpoint:ep,requestWords:0,responseWords:0,transport:"text"}]};
const grant={origin:"http://127.0.0.1:9999",contract:{schemaVersion:1,endpoints:[ep]},aliases:{read:0},clientFactory:()=>({call:async()=>"valid 🌊"})};
function fixture(callback,main=[0x41,1,0x42,42,0x42,0,0x10,0,0x1a,0x41,0],meta=schema){
 const data=[...new TextEncoder().encode(JSON.stringify(meta)),0];
 // 0 text_start, 1 take_text, 2 drop, 3 numeric start, 4 main, 5 meta, 6 complete
 return new Uint8Array([0,0x61,0x73,0x6d,1,0,0,0,
  ...section(1,v([type([i32,i64,i64],[i64]),type([i32,i32],[i64]),type([i64],[]),type([i32,i64,i32,i32],[i64]),type([],[i32]),type([i32,i32,i64],[])])),
  ...section(2,v([imp("tern_api_text_start",0),imp("tern_api_take_text",1),imp("tern_text_drop",2),imp("tern_api_start",3)])),
  ...section(3,v([4,4,5])),
  ...section(5,v([[0,1]])),
  ...section(7,v([exp("tern_main",0,4),exp("tern_api_meta",0,5),exp("tern_api_complete",0,6),exp("memory",2,0)])),
  ...section(10,v([body(main),body([0x41,0]),body(callback)])),
  ...section(11,v([[0,0x41,0,0x0b,...v(data)]]))
 ]);
}
const take=[0x20,0,0x20,1,0x10,1,0x10,2];
const errors=[];
let app=await instantiateTern(fixture(take),()=>{},null,e=>errors.push(e),grant);
assert.equal(app.run(),0);await new Promise(r=>setTimeout(r,20));assert.deepEqual(errors,[]);app.dispose();
for(const [code,pattern] of [
 [[...take,...take],/reused Text completion token/],
 [[0x20,0,0x41,0,0x10,1,0x10,2],/invalid or reused/],
 [[0x41,2,0x20,1,0x10,1,0x10,2],/invalid or reused/],
 [[],/completion not consumed/]
]){
 errors.length=0;
 app=await instantiateTern(fixture(code),()=>{},null,e=>errors.push(e),grant);
 app.run();await new Promise(r=>setTimeout(r,20));
 assert.equal(errors.length,1);assert.match(String(errors[0]),pattern);
 assert.throws(()=>app.run(),/disposed/);
}
app=await instantiateTern(fixture(take,[0x41,1,0x41,1,0x10,1,0x10,2,0x41,0]),()=>{},null,e=>errors.push(e),grant);
assert.throws(()=>app.run(),/invalid or reused/);
app=await instantiateTern(fixture(take,[0x41,1,0x42,42,0x41,0,0x41,0,0x10,3,0x1a,0x41,0]),()=>{},null,e=>errors.push(e),grant);
assert.throws(()=>app.run(),/wrong API transport/);
for(const patch of [
 s=>s.schemaVersion=2,
 s=>s.sites[0].transport="words",
 s=>s.sites[0].transport="bad",
 s=>s.sites[0].requestWords=1,
 s=>s.sites[0].responseWords=1
]){
 const bad=structuredClone(schema);patch(bad);
 await assert.rejects(instantiateTern(fixture(take,undefined,bad),()=>{},null,console.error,grant),/TERN-R0601|Unsupported wire type/);
}
console.log("Forged Wasm Text API: wrong/reused token, site, missing consumption, pre-completion call, wrong transport and metadata tamper denied.");
