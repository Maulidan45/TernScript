import assert from "node:assert/strict";
import {instantiateTern} from "../targets/wasm/tern-host.mjs";
const u=n=>{const a=[];do{let b=n&127;n>>>=7;a.push(b|(n?128:0))}while(n);return a};
const signed=n=>{n=BigInt(n);const a=[];for(;;){const b=Number(n&127n);n>>=7n;const done=(n===0n&&!(b&64))||(n===-1n&&!!(b&64));a.push(b|(done?0:128));if(done)return a}};
const v=a=>[...u(a.length),...a.flat()],str=s=>v([...new TextEncoder().encode(s)]),section=(i,b)=>[i,...u(b.length),...b],type=(a,r)=>[0x60,...v(a),...v(r)],imp=(n,t)=>[...str("env"),...str(n),0,...u(t)],exp=(n,k,i)=>[...str(n),k,...u(i)];
const P=n=>[0x41,...signed(n)],I=n=>[0x42,...signed(n)];
const data=(offset,s)=>[0,...P(offset),0x0b,...v([...new TextEncoder().encode(s),0])];
function wasm(id,classes,{params=[0x7f,0x7f],args=[...P(0),...P(128)],raw=null,start=false}={}){
 const body=[0,...args,0x10,0,0x41,0,0x0b];
 const segments=[data(0,id),data(128,classes)];
 if(raw)segments.push([0,...P(128),0x0b,...v(raw)]);
 // A start function would try to access the UI before the host holds an instance.
 const startBody=[0,...args,0x10,0,0x0b];
 const types=[type(params,[]),type([],[0x7f]),type([],[])];
 return new Uint8Array([0,0x61,0x73,0x6d,1,0,0,0,
   ...section(1,v(types)),...section(2,v([imp("tern_ui_set_classes",0)])),
   ...section(3,v(start?[1,2]:[1])),...section(5,v([[0,1]])),...section(7,v([exp("tern_main",0,1),exp("memory",2,0)])),
   ...(start?section(8,u(2)):[]),...section(10,v(start?[[...u(body.length),...body],[...u(startBody.length),...startBody]]:[[...u(body.length),...body]])),...section(11,v(segments))]);
}
function fixture(){
 const nodes={};
 function make(id){const n={id,attrs:{"class":"initial","data-owner":"untouched"},ownerDocument:null,setAttribute(k,v){assert.equal(k,"class");this.attrs[k]=v}};nodes[id]=n;return n}
 const root=make("root"),inside=make("inside"),outside=make("outside");
 const doc={getElementById:id=>nodes[id]};
 root.ownerDocument=doc;root.contains=n=>n===root||n===inside;
 return {root,inside,outside};
}
let count=0;
for(const classes of ["","bg-blue-600 text-white rounded-lg","sm:p-8 hover:bg-blue-500","w-1/2 p-1.5 -mt-1","x".repeat(64),Array.from({length:32},(_,i)=>"c"+i).join(" ")]){
 const f=fixture(),app=await instantiateTern(wasm("inside",classes),()=>{},f.root);
 assert.equal(app.run(),0);
 assert.equal(f.inside.attrs.class,classes);
 assert.equal(f.inside.attrs["data-owner"],"untouched");
 assert.equal(f.outside.attrs.class,"initial");app.dispose();count+=4;
}
const bad=[
 ["outside","ok",{},/TERN-R0202/],["missing","ok",{},/TERN-R0202/],
 ["x\n","ok",{},/TERN-R0205/],["x".repeat(65),"ok",{},/oversized/],
 ["inside","x\n",{},/TERN-R0205/],["inside","x\ty",{},/TERN-R0205/],
 ["inside","x  y",{},/TERN-R0205/],["inside","x x",{},/TERN-R0205/],
 ["inside"," x",{},/TERN-R0205/],["inside","x ",{},/TERN-R0205/],
 ["inside","x\"onclick",{},/TERN-R0205/],["inside","[url(http://x)]",{},/TERN-R0205/],
 ["inside","a💙",{},/TERN-R0205/],["inside","x".repeat(65),{},/TERN-R0205/],
 ["inside",Array.from({length:33},(_,i)=>"c"+i).join(" "),{},/TERN-R0205/],
 ["inside",Array.from({length:8},(_,i)=>String.fromCharCode(97+i).repeat(64)).join(" "),{},/oversized/],
 ["inside","ok",{args:[...P(0),...P(65536)]},/out of bounds/],
 ["inside","ok",{params:[0x7e,0x7f],args:[...I(0),...P(128)]},/class ABI/],
 ["inside","ok",{params:[0x7f],args:P(0)},/class ABI/],
 ["inside","ok",{params:[0x7f,0x7f,0x7f],args:[...P(0),...P(128),...P(0)]},/class ABI/],
 ["inside","ok",{raw:[0xff,0]},/UTF-8|encoded data/],
];
for(const [id,classes,opts,err] of bad){
 const f=fixture(),app=await instantiateTern(wasm(id,classes,opts),()=>{},f.root);
 assert.throws(()=>app.run(),err);
 assert.equal(f.inside.attrs.class,"initial");assert.equal(f.outside.attrs.class,"initial");app.dispose();count+=3;
}
const noGrant=await instantiateTern(wasm("inside","ok"),()=>{});
assert.throws(()=>noGrant.run(),/TERN-R0201/);count++;
{
 const f=fixture();
 await assert.rejects(()=>instantiateTern(wasm("inside","ok",{start:true}),()=>{},f.root),/class ABI/);
 assert.equal(f.inside.attrs.class,"initial");count+=2;
}
console.log(`PASS ${count} independent forged Wasm and scope/class-token mutation checks`);
