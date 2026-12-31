import {readFile} from "node:fs/promises"
import assert from "node:assert/strict"
import {instantiateTern} from "../targets/wasm/tern-host.mjs"
const bytes=await readFile(process.argv[2])
function dom(){
 let root,outside;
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
 const document={createElement:tag=>new Node(tag),getElementById(id){
   if(id==="outside")return outside;const find=n=>n.id===id?n:n.children.map(find).find(Boolean);return find(root)
 }};
 root=new Node("main");root.id="root";outside=new Node("input");outside.id="outside";outside.type="text";outside.value="private";
 return {root,document,outside}
}
const a=dom(),b=dom(),errors=[]
const denied=await instantiateTern(bytes,()=>{});assert.throws(()=>denied.run(),/TERN-R0201/)
const app=await instantiateTern(bytes,()=>{},a.root,e=>errors.push(e));app.run()
const other=await instantiateTern(bytes,()=>{},b.root,e=>{throw e});other.run()
const by=(d,id)=>d.document.getElementById(id),input=by(a,"entry"),button=by(a,"inspect"),out=by(a,"output");
assert.equal(out.textContent,'"Halo 🌊"')
for(const [value,want] of [
 ['{"name":"<img src=x onerror=alert(1)>🌊"}','"<img src=x onerror=alert(1)>🌊"'],
 ['{"name":"first","name":"last"}','JSON tidak valid'],
 ['{"name":"ok","ignored":{"x":1,"x":2}}','JSON tidak valid'],
 ['{}','Properti name belum tersedia'],
 ['{"name":null}','name bernilai null'],
 ['not JSON','JSON tidak valid']
]){input.value=value;button.click();assert.equal(out.textContent,want)}
for(let i=0;i<1500;i++){input.value=JSON.stringify({name:"a"+i+"🌊"});button.click();assert.equal(out.textContent,JSON.stringify("a"+i+"🌊"))}
assert.equal(errors.length,0);assert.equal(a.outside.value,"private")
assert.equal(by(b,"output").textContent,'"Halo 🌊"')
input.value='{"name":42}';button.click();assert.equal(errors.length,1);assert.match(String(errors[0]),/TERN-R0505/)
assert.equal(a.root.children.length,0);assert.equal(button.listeners.size,0)
assert.throws(()=>app.run(),/disposed/)
by(b,"entry").value='{"name":"second"}';by(b,"inspect").click();assert.equal(by(b,"output").textContent,'"second"')
other.dispose();assert.equal(b.root.children.length,0)
console.log("Actual compiled Wasm JSON UI: 1500 events, duplicate/malformed/missing/null, literal HTML display, strict type fault disposal and root isolation PASS.")
