import assert from "node:assert/strict";
import {instantiateTern} from "../targets/wasm/tern-host.mjs";
import {createContractClient} from "../targets/web/contract-client.mjs";
import {readFileSync} from "node:fs";
const [origin,mode]=process.argv.slice(2);
function dom(){
 let root;
 class Node {
  constructor(doc,tag){this.ownerDocument=doc;this.tagName=tag;this.id="";this.textContent="";this.value="";this.type="";this.disabled=false;this.children=[];this.parent=null;this.listeners=new Set()}
  contains(n){return this===n||this.children.some(c=>c.contains(n))}
  appendChild(n){n.parent=this;this.children.push(n)}
  remove(){if(this.parent){this.parent.children=this.parent.children.filter(x=>x!==this);this.parent=null}}
  addEventListener(k,f){assert.equal(k,"click");this.listeners.add(f)}
  removeEventListener(k,f){assert.equal(k,"click");this.listeners.delete(f)}
  click(){if(!this.disabled)for(const f of this.listeners)f()}
  set innerHTML(_){throw Error("raw HTML injection")}
 }
 const doc={createElement:t=>new Node(doc,t),getElementById(id){const find=n=>n.id===id?n:n.children.map(find).find(Boolean);return find(root)}};
 root=new Node(doc,"main");root.id="root";return {root,get:id=>doc.getElementById(id)}
}
const response=await fetch(origin+"/app.wasm");
assert.equal(response.status,200);
const bytes=await response.arrayBuffer(),contract=await (await fetch(origin+"/contracts.json")).json();
const servedHost=await (await fetch(origin+"/tern-host.mjs")).text();
assert.equal(servedHost,readFileSync(new URL("../targets/wasm/tern-host.mjs",import.meta.url),"utf8"));
const d=dom(),errors=[];
const fetchImpl=(url,opts)=>fetch(url,{...opts,headers:{...Object.fromEntries(new Headers(opts.headers)),Origin:origin}});
const app=await instantiateTern(bytes,()=>{},d.root,e=>errors.push(e),{origin,contract,aliases:{write:0,read:1},clientFactory:createContractClient,fetchImpl});
app.run();
const note="Dev: Unicode 🌊 <b>literal</b> O'Reilly";
if(mode==="write"){d.get("entry").value=note;d.get("save").click()}
else d.get("load").click();
const until=Date.now()+6000;
while(d.get("save").disabled){if(Date.now()>until)throw Error("dev UI completion timeout");await new Promise(r=>setTimeout(r,15))}
assert.equal(d.get("output").textContent,note);
assert.deepEqual(errors,[]);
app.dispose();assert.equal(d.root.children.length,0);
console.log("Compiled Wasm note "+mode+" through unified dev origin PASS.");
