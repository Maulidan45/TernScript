import assert from "node:assert/strict";
import fs from "node:fs";
import {instantiateTern} from "../targets/wasm/tern-host.mjs";
import {createContractClient} from "../targets/web/contract-client.mjs";
const [origin,wasmFile,contractFile,mode]=process.argv.slice(2);
const bytes=fs.readFileSync(wasmFile),contract=JSON.parse(fs.readFileSync(contractFile,"utf8"));
function mockDOM(){
 let root;
 class Node{
  constructor(doc,tag){this.ownerDocument=doc;this.tagName=tag;this.id="";this.textContent="";this.value="";this.type="";this.disabled=false;this.children=[];this.parent=null;this.listeners=new Set()}
  contains(n){return n===this||this.children.some(c=>c.contains(n))}
  appendChild(n){n.parent=this;this.children.push(n)}
  remove(){if(this.parent){this.parent.children=this.parent.children.filter(x=>x!==this);this.parent=null}}
  addEventListener(k,f){assert.equal(k,"click");this.listeners.add(f)}
  removeEventListener(k,f){assert.equal(k,"click");this.listeners.delete(f)}
  click(force=false){if(!this.disabled||force)for(const f of [...this.listeners])f()}
  set innerHTML(_){throw Error("unexpected HTML write")}
 }
 const doc={createElement:t=>new Node(doc,t),getElementById(id){const find=n=>n.id===id?n:n.children.map(find).find(Boolean);return find(root)}};
 root=new Node(doc,"main");root.id="root";return {root,get:id=>doc.getElementById(id)}
}
const wait=async f=>{const end=Date.now()+7000;while(!f()){if(Date.now()>end)throw Error("completion timeout");await new Promise(r=>setTimeout(r,10))}};
const grant={origin,contract,aliases:{write:0,read:1},clientFactory:createContractClient};
let errors=[];
const init=async(extra={})=>{const d=mockDOM();const app=await instantiateTern(bytes,()=>{},d.root,e=>errors.push(e),{...grant,...extra});app.run();return {d,app}};
const note="Unicode 🌊漢é <img src=x onerror=alert(1)> O'Reilly; DROP TABLE notes; --";
if(mode==="write"||mode==="duplex"){
 await assert.rejects(instantiateTern(bytes,()=>{},mockDOM().root,console.error),/grant required/);
 const wrong=structuredClone(contract);wrong.endpoints[0].requestBody.properties.text.type="integer";
 await assert.rejects(instantiateTern(bytes,()=>{},mockDOM().root,console.error,{...grant,contract:wrong}),/differs/);
 const protectedContract=structuredClone(contract);protectedContract.endpoints[0].authentication="bearer";
 await assert.rejects(instantiateTern(bytes,()=>{},mockDOM().root,console.error,{...grant,contract:protectedContract}),/authentication cannot be exposed/);
 const page=await fetch(origin+"/");assert.equal(page.status,200);assert.match(page.headers.get("content-security-policy"),/wasm-unsafe-eval/);
 const served=await fetch(origin+"/app.wasm");assert.deepEqual(Buffer.from(await served.arrayBuffer()),bytes);
 assert.equal((await fetch(origin+"/etc/passwd")).status,404);
 assert.equal((await fetch(origin+"/notes/42",{method:"POST",headers:{Origin:"https://wrong.example","Content-Type":"application/json"},body:'{"text":"wrong"}'})).status,403);
 const {d,app}=await init();
 const send=d.get("save"),input=d.get("entry");
 // Encoded quotes exceed request budget, returns invalid synchronously, no HTTP.
 input.value='"'.repeat(9000);send.click();assert(!send.disabled);assert.match(d.get("status").textContent,/invalid/);
 for(const value of ["first 🌊",note]){
   input.value=value;send.click();assert(send.disabled);
   // Request uses snapshot, not owner handle or mutable DOM value after return.
   input.value="changed before async dispatch";send.click(true);
   await wait(()=>!send.disabled);
   assert.equal(d.get("output").textContent,value);
 }
 if(mode==="duplex"){
   d.get("load").click();await wait(()=>!d.get("load").disabled);
   assert.equal(d.get("output").textContent,note);
   console.log("Same native listener: GET note after POST without restarting PASS.");
 }
 assert.deepEqual(errors,[]);app.dispose();assert.equal(d.root.children.length,0);
 // Mock pending API: cancel, stale reply, timeout, invalid response and disposal.
 let complete,calls=0,aborted=false;
 const delay=(_url,opts)=>{calls++;opts.signal.addEventListener("abort",()=>aborted=true);return new Promise(r=>complete=r)};
 const m=await init({fetchImpl:delay});
 m.d.get("entry").value="snapshot";m.d.get("save").click();
 await wait(()=>calls===1);
 m.d.get("cancel").click();await wait(()=>!m.d.get("save").disabled);
 assert(aborted);assert.match(m.d.get("status").textContent,/Cancelled locally/);
 complete(new Response('"stale"',{headers:{"Content-Type":"application/json"}}));
 await new Promise(r=>setTimeout(r,25));assert.equal(m.d.get("output").textContent,"");
 m.d.get("save").click();m.app.dispose();
 await new Promise(r=>setTimeout(r,25));assert.equal(calls,1);assert.equal(m.d.root.children.length,0);
 for(const reply of ['123','"a\\u0000b"','"\\ud800"',JSON.stringify("x".repeat(65536)),null]){
   const fake=reply===null?()=>new Promise(()=>{}):()=>Promise.resolve(new Response(reply,{headers:{"Content-Type":"application/json"}}));
   const q=await init({fetchImpl:fake});
   q.d.get("load").click();await wait(()=>!q.d.get("load").disabled);
   assert.match(q.d.get("status").textContent,/Request failed/);assert.equal(q.d.get("output").textContent,"");
   q.app.dispose();
 }
 assert.deepEqual(errors,[]);
 console.log("Text Wasm POST through real same-origin proxy: Unicode and literal HTML/SQL data, copied request, duplicate/budget/grants, cancellation/late reply/timeout/malformed response/dispose PASS.");
}else{
 const {d,app}=await init();
 d.get("load").click();await wait(()=>!d.get("load").disabled);
 assert.equal(d.get("output").textContent,note);
 assert.deepEqual(errors,[]);app.dispose();
 console.log("Text Wasm GET through real same-origin proxy after native backend restart: persisted Unicode note loaded PASS.");
}
