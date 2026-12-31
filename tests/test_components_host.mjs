import fs from "node:fs"
import assert from "node:assert/strict"
import {instantiateTern} from "../targets/wasm/tern-host.mjs"
class Node {
  constructor(doc,tag="div",id=""){this.ownerDocument=doc;this.tagName=tag;this.id=id;this.children=[];this.parent=null;this.listeners=new Set();this.textContent=""}
  contains(n){return n===this||this.children.some(c=>c.contains(n))}
  append(n){n.remove();n.parent=this;this.children.push(n)}
  appendChild(n){this.append(n)}
  remove(){if(this.parent){this.parent.children=this.parent.children.filter(n=>n!==this);this.parent=null}}
  addEventListener(t,fn){assert.equal(t,"click");this.listeners.add(fn)}
  removeEventListener(t,fn){assert.equal(t,"click");this.listeners.delete(fn)}
  click(){for(const fn of [...this.listeners])fn({target:this,context:999})}
  setAttribute(k,v){this[k]=v}
}
function fixture(){
  let body
  const doc={createElement:tag=>new Node(doc,tag),getElementById(id){const walk=n=>n.id===id?n:n.children.map(walk).find(Boolean);return walk(body)}}
  body=new Node(doc,"body","body")
  const root=new Node(doc,"main","root"),inside=new Node(doc,"button","inside"),outside=new Node(doc,"button","outside"),keep=new Node(doc,"p","keep")
  root.append(inside);root.append(keep);body.append(root);body.append(outside);keep.textContent="caller owned"
  return {doc,body,root,inside,outside,keep}
}
const u=n=>{const a=[];do{const b=n&127;n>>>=7;a.push(b|(n?128:0))}while(n);return a}
const signed=n=>{n=BigInt(n);const a=[];for(;;){const b=Number(n&127n);n>>=7n;const done=(n===0n&&!(b&64))||(n===-1n&&!!(b&64));a.push(b|(done?0:128));if(done)return a}}
const v=a=>[...u(a.length),...a.flat()],str=s=>v([...new TextEncoder().encode(s)]),section=(i,b)=>[i,...u(b.length),...b],type=(a,r)=>[0x60,...v(a),...v(r)],imp=(n,t)=>[...str("env"),...str(n),0,...u(t)],exp=(n,k,i)=>[...str(n),k,...u(i)]
const P=n=>[0x41,...signed(n)],I=n=>[0x42,...signed(n)]
const data=(offset,s)=>[0,...P(offset),0x0b,...v([...new TextEncoder().encode(s),0])]
function forged({name="tern_ui_on_click_int",id="inside",params=[0x7f,0x7f,0x7e],args=[...P(0),...P(0),...I(-9223372036854775808n)],count=1,repeat=1,missing=null,metaCalls=false}={}){
  const calls=Array.from({length:repeat},()=>[...args,0x10,0]).flat()
  const main=[0,...calls,...P(0),0x0b],dispatch=[0,0x0b]
  const meta=[0,...(metaCalls?[...args,0x10,0]:[]),...P(count),0x0b]
  const types=[type(params,[]),type([],[0x7f]),type([0x7f,0x7e],[]),type([],[0x7f])]
  const exports=[exp("tern_main",0,1),exp("memory",2,0)]
  if(missing!=="dispatch")exports.push(exp("tern_event_int",0,2))
  if(missing!=="count")exports.push(exp("tern_event_int_count",0,3))
  return new Uint8Array([0,0x61,0x73,0x6d,1,0,0,0,...section(1,v(types)),...section(2,v([imp(name,0)])),...section(3,v([1,2,3])),...section(5,v([[0,1]])),...section(7,v(exports)),...section(10,v([main,dispatch,meta].map(b=>[...u(b.length),...b]))),...section(11,v([data(0,id)]))])
}
let checks=0
function check(ok,msg){assert(ok,msg);checks++}
{
 const f=fixture(),app=await instantiateTern(forged(),()=>{},f.root)
 check(app.run()===0);check(f.inside.listeners.size===1)
 app.dispose();check(f.inside.listeners.size===0)
}
for(const [options,pattern] of [
 [{args:[...P(0),...P(-1),...I(1)]},/context click ABI/],
 [{args:[...P(0),...P(1),...I(1)]},/context click ABI/],
 [{params:[0x7f,0x7f,0x7f],args:[...P(0),...P(0),...P(1)]},/context click ABI/],
 [{params:[0x7f,0x7e],args:[...P(0),...I(2)]},/context click ABI/],
 [{params:[0x7e,0x7f,0x7e],args:[...I(0),...P(0),...I(1)]},/context click ABI/],
 [{params:[0x7f,0x7f,0x7e,0x7f],args:[...P(0),...P(0),...I(1),...P(3)]},/context click ABI/],
 [{id:"outside"},/outside UI root/],
 [{id:"missing"},/outside UI root/],
 [{id:"x y"},/invalid UI element id/],
 [{args:[...P(65536),...P(0),...I(1)]},/out of bounds/],
 [{repeat:257},/event limit/],
 [{name:"tern_ui_remove",id:"root",params:[0x7f],args:P(0)},/generated subtree/],
 [{name:"tern_ui_remove",id:"keep",params:[0x7f],args:P(0)},/generated subtree/],
 [{name:"tern_ui_remove",id:"outside",params:[0x7f],args:P(0)},/outside UI root/],
 [{name:"tern_ui_remove",params:[0x7e],args:I(0)},/remove ABI/],
 [{name:"tern_ui_remove",params:[0x7f,0x7f],args:[...P(0),...P(0)]},/remove ABI/]
]){
 const f=fixture(),app=await instantiateTern(forged(options),()=>{},f.root)
 assert.throws(()=>app.run(),pattern);checks++
 check(f.root.contains(f.keep)&&f.keep.textContent==="caller owned")
 check(f.inside.listeners.size===0&&f.outside.listeners.size===0)
 assert.throws(()=>app.run(),/disposed/);checks++
}
for(const options of [{missing:"dispatch"},{missing:"count"},{count:0},{count:-1},{count:257},{metaCalls:true}]){
 const f=fixture();await assert.rejects(()=>instantiateTern(forged(options),()=>{},f.root),/contextual event|capability not granted/);checks++
 check(f.inside.listeners.size===0)
}
{
 const a=await instantiateTern(forged(),()=>{})
 assert.throws(()=>a.run(),/TERN-R0201/);checks++
}
{
 const f=fixture(),errors=[],bytes=fs.readFileSync(process.argv[2])
 const app=await instantiateTern(bytes,()=>{},f.root,e=>errors.push(String(e)));app.run()
 const node=id=>f.doc.getElementById(id),value=id=>node(id).textContent
 check(value("left_value")==="0"&&value("right_value")==="10")
 node("left_add").click();node("right_add").click();check(value("left_value")==="1"&&value("right_value")==="11")
 node("min").click();check(value("context")==="-9223372036854775808")
 node("max").click();check(value("context")==="9223372036854775807")
 const old=node("left_add"),foreign=new Node(f.doc,"p","foreign")
 node("left_card").append(foreign)
 node("remove_left").click();check(foreign.parent&&errors.pop().includes("generated subtree"))
 foreign.remove()
 node("remove_left").click();check(!node("left_card")&&old.listeners.size===0)
 // detached object retained by host must never execute old callback
 old.click();node("mount_left").click();check(value("left_value")==="1")
 for(let i=0;i<300;i++){node("remove_left").click();node("mount_left").click()}
 check(errors.length===0&&value("left_value")==="1")
 node("left_add").click();check(value("left_value")==="2")
 const moved=node("right_add");f.body.append(moved);moved.click();check(value("right_value")==="11")
 node("right_card").append(moved);moved.click();check(value("right_value")==="12")
 const mounted=node("left_add");app.dispose()
 check(f.keep.parent===f.root&&f.outside.parent===f.body&&f.root.children.length===2)
 check(mounted.listeners.size===0&&moved.listeners.size===0)
}
console.log("PASS "+checks+" contextual component host, forged Wasm, cleanup and root checks")
