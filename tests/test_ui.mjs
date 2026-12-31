// Real compiled WebAssembly, deterministic simulated DOM (not a browser test).
import {readFile} from "node:fs/promises";
import assert from "node:assert/strict";
import {instantiateTern} from "../targets/wasm/tern-host.mjs";
const data=await readFile(new URL("../examples/ternui/counter.wasm",import.meta.url));
class Element{
  constructor(){this.textContent="";this.listeners=new Set();}
  addEventListener(type,f){assert.equal(type,"click");this.listeners.add(f);}
  removeEventListener(type,f){assert.equal(type,"click");this.listeners.delete(f);}
  click(){for(const f of this.listeners)f();}
}
const elements=Object.fromEntries(["count","title","increment","decrement","outside"].map(id=>[id,new Element()]));
const root={ownerDocument:{getElementById:id=>elements[id]},contains:node=>Object.entries(elements).some(([id,value])=>id!=="outside"&&value===node)};
let denied=await instantiateTern(data,()=>{});
assert.throws(()=>denied.run(),/TERN-R0201/);
const app=await instantiateTern(data,()=>{},root,e=>{throw e;});app.run();
assert.equal(elements.title.textContent,"TernScript counter");assert.equal(elements.count.textContent,"0");
elements.increment.click();elements.increment.click();elements.decrement.click();assert.equal(elements.count.textContent,"1");
elements.count.textContent="9223372036854775807";assert.throws(()=>elements.increment.click(),/TERN-R0001/);
app.dispose();elements.count.textContent="4";elements.increment.click();assert.equal(elements.count.textContent,"4");
console.log("UI: real Wasm event handlers, scoped DOM host permission, counter update, overflow and disposal passed (simulated DOM).");
