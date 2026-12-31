import {readFile} from "node:fs/promises";
import assert from "node:assert/strict";
import {instantiateTern} from "../targets/wasm/tern-host.mjs";
function dom(){
 class Node {
   constructor(tag){this.tagName=tag;this.id="";this.textContent="";this.value="";this.type="";this.children=[];this.parent=null;this.listeners=new Set();this.ownerDocument=document}
   appendChild(n){n.parent=this;this.children.push(n)}
   contains(n){return this===n||this.children.some(x=>x.contains(n))}
   remove(){if(this.parent){this.parent.children=this.parent.children.filter(x=>x!==this);this.parent=null}}
   addEventListener(t,f){assert.equal(t,"click");this.listeners.add(f)}
   removeEventListener(t,f){assert.equal(t,"click");this.listeners.delete(f)}
   click(){for(const f of [...this.listeners])f()}
   set innerHTML(_){throw new Error("unexpected raw HTML")}
 }
 let root;const document={createElement:tag=>new Node(tag),getElementById(id){const find=n=>n.id===id?n:n.children.map(find).find(Boolean);return find(root)}};
 root=new Node("main");root.id="root";return {root,get:id=>document.getElementById(id)}
}
const bytes=await readFile(process.argv[2]),pendingWasm=await readFile(process.argv[3]),contract=JSON.parse(await readFile(process.argv[4],"utf8"));
const a=dom(),b=dom(),errors=[];
const first=await instantiateTern(bytes,()=>{},a.root,e=>errors.push(e));
const second=await instantiateTern(bytes,()=>{},b.root,e=>{throw e});
first.run();second.run();
const input=a.get("index"),button=a.get("select"),out=a.get("output");
const expected=["-9223372036854775808","42","9223372036854775807"];
for(let i=0;i<1500;i++){input.value=String(i%3);button.click();assert.equal(out.textContent,expected[i%3])}
assert.equal(errors.length,0);assert.equal(b.get("output").textContent,"42");
input.value="3";button.click();assert.equal(errors.length,1);assert.match(String(errors[0]),/TERN-R0502.*index out of bounds/);
assert.equal(a.root.children.length,0);assert.equal(button.listeners.size,0);
assert.throws(()=>first.run(),/disposed/);
b.get("index").value="2";b.get("select").click();assert.equal(b.get("output").textContent,expected[2]);second.dispose();
assert.equal(b.root.children.length,0);
const denied=await instantiateTern(bytes,()=>{});assert.throws(()=>denied.run(),/TERN-R0201/);

// Actual compiled list+Text API Wasm; pending mock request aborted by list
// fault and late completion must not reach application or resurrect DOM.
const d=dom(),log=[],faults=[];let delayed,signal,calls=0;
const app=await instantiateTern(pendingWasm,x=>log.push(x),d.root,e=>faults.push(e),{
 origin:"http://127.0.0.1:9999",contract,aliases:{read:1},
 clientFactory:()=>({call:(index,id,body,s)=>{calls++;signal=s;return new Promise(resolve=>{delayed=resolve})}})
});
app.run();d.get("start").click();await Promise.resolve();await Promise.resolve();
assert.equal(calls,1);assert.equal(signal.aborted,false);
const trap=d.get("trap");trap.click();assert.equal(faults.length,1);assert.match(String(faults[0]),/TERN-R0502/);
assert.equal(signal.aborted,true);assert.equal(d.root.children.length,0);assert.equal(trap.listeners.size,0);
delayed("late response");await new Promise(r=>setTimeout(r,20));
assert.equal(log.join(""),"");assert.equal(faults.length,1);assert.throws(()=>app.run(),/disposed/);
console.log("Actual Wasm List UI: 1500 event invocations, exact signed64 display, owner cleanup, grant denial, trap disposal, independent instances and aborted pending API/late result PASS.");
