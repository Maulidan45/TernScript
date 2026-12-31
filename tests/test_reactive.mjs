import {readFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
import {instantiateTern} from '../targets/wasm/tern-host.mjs';
class Node {
 constructor(doc,tag='main'){this.ownerDocument=doc;this.tag=tag;this.id='';this.textContent='';this.children=[];this.parent=null;this.listeners=new Set();}
 contains(n){return n===this||this.children.some(c=>c.contains(n));}
 appendChild(n){n.parent=this;this.children.push(n);}
 remove(){if(this.parent){this.parent.children=this.parent.children.filter(c=>c!==this);this.parent=null;}}
 addEventListener(type,f){assert.equal(type,'click');this.listeners.add(f);}
 removeEventListener(type,f){assert.equal(type,'click');this.listeners.delete(f);}
 click(){for(const f of this.listeners)f();}
}
const outside={id:'outside'};
const document={createElement:tag=>new Node(document,tag),getElementById(id){if(id==='outside')return outside;const walk=n=>n.id===id?n:n.children.map(walk).find(Boolean);return walk(root);}};
const root=new Node(document);root.id='root';
const bytes=await readFile(new URL('../examples/reactive/counter.wasm',import.meta.url));
const denied=await instantiateTern(bytes,()=>{});assert.throws(()=>denied.run(),/TERN-R0201/);
const app=await instantiateTern(bytes,()=>{},root,e=>{throw e;});
app.run();
assert.equal(root.children.length,4);
assert.equal(document.getElementById('value').textContent,'0');
assert.equal(document.getElementById('mirror').textContent,'0');
const button=document.getElementById('increment');button.click();button.click();
assert.equal(document.getElementById('value').textContent,'2');
assert.equal(document.getElementById('mirror').textContent,'2');
assert.throws(()=>app.run(),/already run/);
app.dispose();assert.equal(root.children.length,0);assert.equal(button.listeners.size,0);assert.equal(document.getElementById('outside'),outside);
console.log('Reactive Wasm: dynamic allowlisted DOM creation, per-instance Int state, two automatic bindings, click callback, explicit root and teardown PASS (simulated DOM).');
