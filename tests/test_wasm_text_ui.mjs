import {readFile} from "node:fs/promises";
import assert from "node:assert/strict";
import {instantiateTern} from "../targets/wasm/tern-host.mjs";
const bytes=await readFile(process.argv[2]);
function dom(){
 class Node{
   constructor(tag){this.tagName=tag;this.id="";this.textContent="";this.value="";this.type="";this.children=[];this.parent=null;this.listeners=new Set();this.ownerDocument=document}
   appendChild(n){n.parent=this;this.children.push(n)}
   contains(n){return this===n||this.children.some(x=>x.contains(n))}
   remove(){if(this.parent){this.parent.children=this.parent.children.filter(x=>x!==this);this.parent=null}}
   addEventListener(t,f){assert.equal(t,"click");this.listeners.add(f)}
   removeEventListener(t,f){assert.equal(t,"click");this.listeners.delete(f)}
   click(){for(const f of [...this.listeners])f()}
   set innerHTML(_){throw new Error("unexpected HTML write")}
 }
 let root,outside;
 const document={createElement:tag=>new Node(tag),getElementById(id){
   if(id==="outside")return outside;const find=n=>n.id===id?n:n.children.map(find).find(Boolean);return find(root)
 }};
 root=new Node("main");root.id="root";
 outside=new Node("input");outside.id="outside";outside.type="text";outside.value="secret";
 return {root,document,outside}
}
const denied=await instantiateTern(bytes,()=>{});assert.throws(()=>denied.run(),/TERN-R0201/);
const a=dom(),b=dom(),messages=[];
const app=await instantiateTern(bytes,()=>{},a.root,e=>messages.push(e));
const second=await instantiateTern(bytes,()=>{},b.root,e=>{throw e});
app.run();second.run();
const by=(doc,id)=>doc.getElementById(id);
assert.equal(by(a.document,"output").textContent,"Halo 🌊");
let input=by(a.document,"entry"),button=by(a.document,"submit"),output=by(a.document,"output");
assert.equal(input.type,"text");assert.equal(input.maxLength,16384);
input.value="<img src=x onerror=alert(1)>🌊漢é";
button.click();assert.equal(output.textContent,input.value+" 🌊");
assert.equal(by(b.document,"output").textContent,"Halo 🌊");
for(let i=0;i<1500;i++){input.value="a"+i;button.click();assert.equal(output.textContent,input.value+" 🌊")}
assert.equal(messages.length,0);assert.equal(a.outside.value,"secret");
input.value="\ud800";
button.click();assert.equal(messages.length,1);assert.match(String(messages[0]),/TERN-R0501/);
assert.equal(a.root.children.length,0);assert.equal(button.listeners.size,0);
assert.throws(()=>app.run(),/disposed/);
input.value="later";button.click();assert.equal(messages.length,1);
assert.equal(by(b.document,"output").textContent,"Halo 🌊");
const bInput=by(b.document,"entry"),bButton=by(b.document,"submit");
bInput.value="b";bButton.click();assert.equal(by(b.document,"output").textContent,"b 🌊");
second.dispose();assert.equal(b.root.children.length,0);assert.equal(bButton.listeners.size,0);
for(const bad of ["x".repeat(16385),"🌊".repeat(4097),"a\0b","a\nb"]){
 const d=dom(),errors=[];
 const x=await instantiateTern(bytes,()=>{},d.root,e=>errors.push(e));x.run();
 by(d.document,"entry").value=bad;by(d.document,"submit").click();
 assert.equal(errors.length,1);assert.equal(d.root.children.length,0);
}
// Move granted input outside its root: read must fail closed, not expose its content.
{
 const d=dom(),errors=[];const x=await instantiateTern(bytes,()=>{},d.root,e=>errors.push(e));x.run();
 by(d.document,"entry").remove();d.outside.id="entry";
 by(d.document,"submit").click();assert.match(String(errors[0]),/TERN-R0202/);
}
console.log("Actual Wasm Text UI: Unicode, literal HTML display, 1500 events/cleanup, scoped root, quotas, invalid UTF16/NUL/newline, trap disposal and instance independence PASS.");
