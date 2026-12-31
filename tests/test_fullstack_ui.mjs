import assert from "node:assert/strict"
import fs from "node:fs"
import {instantiateTern} from "../targets/wasm/tern-host.mjs"
import {createContractClient} from "../targets/web/contract-client.mjs"
const [origin,wasmFile,contractFile,mode]=process.argv.slice(2)
const contract=JSON.parse(fs.readFileSync(contractFile,"utf8"))
const bytes=fs.readFileSync(wasmFile)
function mockDOM(){
 let root
 class Node{
  constructor(doc,tag){this.ownerDocument=doc;this.tagName=tag.toUpperCase();this.id="";this.textContent="";this.value="";this.disabled=false;this.children=[];this.parent=null;this.listeners=new Set()}
  contains(n){return n===this||this.children.some(c=>c.contains(n))}
  appendChild(n){n.parent=this;this.children.push(n)}
  remove(){if(this.parent){this.parent.children=this.parent.children.filter(x=>x!==this);this.parent=null}}
  addEventListener(k,f){assert.equal(k,"click");this.listeners.add(f)}
  removeEventListener(k,f){assert.equal(k,"click");this.listeners.delete(f)}
  click(force=false){if(!this.disabled||force)for(const f of this.listeners)f()}
 }
 const doc={createElement:t=>new Node(doc,t),getElementById(id){const find=n=>n.id===id?n:n.children.map(find).find(Boolean);return find(root)}}
 root=new Node(doc,"main");root.id="root";return {root,get:id=>doc.getElementById(id)}
}
const wait=async f=>{const deadline=Date.now()+7000;while(!f()){if(Date.now()>deadline)throw Error("completion timeout");await new Promise(r=>setTimeout(r,10))}}
const grant={origin,contract,aliases:{counter:0},clientFactory:createContractClient}
const output=mockDOM()
if(mode==="first"){
 await assert.rejects(instantiateTern(bytes,()=>{},output.root,console.error),/grant required/)
 const wrong=structuredClone(contract);wrong.endpoints[0].path="/different/{id}"
 await assert.rejects(instantiateTern(bytes,()=>{},output.root,console.error,{...grant,contract:wrong}),/differs/)
 const prev=globalThis.location;globalThis.location={origin:"https://different.example"}
 try{await assert.rejects(instantiateTern(bytes,()=>{},output.root,console.error,grant),/same-origin/)}finally{if(prev===undefined)delete globalThis.location;else globalThis.location=prev}
 const page=await fetch(origin+"/");assert.equal(page.status,200);assert.match(page.headers.get("content-security-policy"),/wasm-unsafe-eval/);assert.match(await page.text(),/TernScript Persistent Counter/)
 const wasm=await fetch(origin+"/app.wasm");assert.equal(wasm.status,200);assert.deepEqual(Buffer.from(await wasm.arrayBuffer()),bytes)
 assert.equal((await fetch(origin+"/etc/passwd")).status,404)
 assert.equal((await fetch(origin+"/counters/42",{method:"POST",headers:{Origin:"https://different.example","Content-Type":"application/json"},body:'{"delta":100}'})).status,403)
}
let errors=[]
const app=await instantiateTern(bytes,()=>{},output.root,e=>errors.push(e),grant)
app.run()
const btn=output.get("submit"),delta=output.get("delta"),status=output.get("status"),value=output.get("value")
if(mode==="first"){
 delta.value="oops";btn.click();assert.equal(errors.length,1);assert.match(String(errors[0]),/invalid Int input/);errors=[]
 for(const [d,want] of [[5,5],[7,12]]) {
  delta.value=String(d);btn.click();assert(btn.disabled);btn.click(true)
  await wait(()=>!btn.disabled)
  assert.equal(value.textContent,String(want));assert.equal(status.textContent,"Saved to TernDB")
 }
}else{
 delta.value="0";btn.click();await wait(()=>!btn.disabled);assert.equal(value.textContent,"12")
}
assert.deepEqual(errors,[]);app.dispose();assert.equal(output.root.children.length,0)
if(mode==="first"){
 // Delay/cancel response; cancellation must never invoke stale callbacks.
 const m=mockDOM();let resolveFetch,aborted=false,calls=0
 const delayed=(_url,options)=>{calls++;options.signal.addEventListener("abort",()=>aborted=true);return new Promise(r=>resolveFetch=r)}
 const test=await instantiateTern(bytes,()=>{},m.root,e=>{throw e},{...grant,fetchImpl:delayed})
 test.run();m.get("submit").click();await wait(()=>calls===1);m.get("cancel").click()
 await wait(()=>!m.get("submit").disabled)
 assert(aborted);assert.match(m.get("status").textContent,/Cancelled locally/);assert.equal(m.get("value").textContent,"0")
 resolveFetch(new Response('{"id":42,"value":999}',{headers:{"Content-Type":"application/json"}}))
 await new Promise(r=>setTimeout(r,30));assert.equal(m.get("value").textContent,"0")
 // Cancel/dispose before networking microtask dispatch.
 m.get("submit").click();test.dispose();await new Promise(r=>setTimeout(r,20));assert.equal(calls,1);assert.equal(m.root.children.length,0)
 // Malformed response and timer paths return typed error status with zero field fallback.
 for(const mock of [
  ()=>Promise.resolve(new Response('{"id":"wrong"}',{headers:{"Content-Type":"application/json"}})),
  ()=>new Promise(()=>{})
 ]){
  const d=mockDOM(),inst=await instantiateTern(bytes,()=>{},d.root,e=>{throw e},{...grant,fetchImpl:mock})
  inst.run();d.get("submit").click();await wait(()=>!d.get("submit").disabled)
  assert.match(d.get("status").textContent,/Request failed/);assert.equal(d.get("value").textContent,"0")
  inst.dispose()
 }
}
console.log(mode==="first"?"Wasm frontend PASS: real proxy + API POST, DOM form/state, grants, duplicate pending, cancel/stale result/disposal/error/timeout":"Wasm frontend PASS: saved data 12 loaded after native backend restart")
