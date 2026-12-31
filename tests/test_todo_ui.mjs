import assert from "node:assert/strict";
import {instantiateTern} from "../targets/wasm/tern-host.mjs";
import {createContractClient} from "../targets/web/contract-client.mjs";
const [origin,mode]=process.argv.slice(2);
function dom(){
 let root;
 class Node{
  constructor(doc,tag){this.ownerDocument=doc;this.tagName=tag;this.id="";this.textContent="";this.value="";this.type="";this.disabled=false;this.children=[];this.parent=null;this.listeners=new Set()}
  contains(n){return this===n||this.children.some(c=>c.contains(n))}
  appendChild(n){n.parent=this;this.children.push(n)}
  remove(){if(this.parent){this.parent.children=this.parent.children.filter(x=>x!==this);this.parent=null}}
  addEventListener(k,f){assert.equal(k,"click");this.listeners.add(f)}
  removeEventListener(k,f){assert.equal(k,"click");this.listeners.delete(f)}
  click(){if(!this.disabled)for(const f of [...this.listeners])f()}
  set innerHTML(_){throw Error("raw HTML injection")}
 }
 const doc={createElement:t=>new Node(doc,t),getElementById(id){const find=n=>n.id===id?n:n.children.map(find).find(Boolean);return find(root)}}
 root=new Node(doc,"main");root.id="root";return {root,get:id=>doc.getElementById(id)}
}
const d=dom(),errors=[],requests=[]
const wasm=await(await fetch(origin+"/app.wasm")).arrayBuffer(),contract=await(await fetch(origin+"/contracts.json")).json()
const fetchImpl=(url,opts)=>{requests.push(String(url));return fetch(url,{...opts,headers:{...Object.fromEntries(new Headers(opts.headers)),Origin:origin}})}
const app=await instantiateTern(wasm,()=>{},d.root,e=>errors.push(e),{origin,contract,aliases:{write:0,read:1,state:2,command:3,summary:4},clientFactory:createContractClient,fetchImpl});
app.run();
const get=id=>d.get(id)
async function ready(){
 const until=Date.now()+6000;
 while(get("status").textContent!=="Ready"){if(Date.now()>until)throw Error(get("status").textContent+" "+errors);await new Promise(r=>setTimeout(r,10))}
 assert.equal(get("save").disabled,false);assert.equal(get("cancel").disabled,true)
}
async function click(id){get(id).click();await ready()}
const title="UI 🌊 <img src=x> O'Reilly"
const updated="Updated 🌊 <b>literal</b>"
await ready()
if(mode==="write"){
 assert.equal(get("total").textContent,"0");
 await click("slot3");assert.equal(get("selected_id").textContent,"3")
 let before=requests.length;get("title_input").value="";get("save").click();assert.equal(requests.length,before);assert.match(get("result").textContent,/512/)
 get("title_input").value="🌊".repeat(129);get("save").click();assert.equal(requests.length,before)
 get("title_input").value=title;await click("save")
 assert.equal(get("loaded_title").textContent,title);assert.equal(get("total").textContent,"1");assert.equal(get("state3").textContent,"Pending")
 await click("complete");assert.equal(get("state3").textContent,"Complete");assert.equal(get("completed").textContent,"1")
 get("title_input").value=updated;await click("save");assert.equal(get("state3").textContent,"Complete")
 await click("reopen");assert.equal(get("state3").textContent,"Pending")
 await click("load");assert.equal(get("loaded_title").textContent,updated)
 await click("slot6");assert.equal(get("selected_id").textContent,"6")
 get("title_input").value="Second";await click("save");await click("complete")
 assert.equal(get("total").textContent,"2");assert.equal(get("pending").textContent,"1");assert.equal(get("completed").textContent,"1")
 await click("delete");assert.equal(get("state6").textContent,"Empty");assert.equal(get("total").textContent,"1")
 await click("slot3");await click("load");await click("complete")
 assert.equal(get("loaded_title").textContent,updated);assert.equal(get("state3").textContent,"Complete")
}else{
 assert.equal(get("total").textContent,"1");assert.equal(get("completed").textContent,"1");assert.equal(get("state3").textContent,"Complete")
 await click("slot3");await click("load");assert.equal(get("loaded_title").textContent,updated)
}
assert.deepEqual(errors,[]);app.dispose();assert.equal(d.root.children.length,0)
console.log("Actual compiled Wasm Todo "+mode+" through real dev/native DB PASS")
