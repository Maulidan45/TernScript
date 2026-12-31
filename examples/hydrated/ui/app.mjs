import {instantiateTern} from "/tern-host.mjs"
const root=document.getElementById("tern-root"),status=document.getElementById("tern-status"),button=document.getElementById("tern-inc")
let active=null,generation=0
async function hydrate(){
  const token=++generation
  try{
    if(!root||!status||!button||!root.contains(status)||!root.contains(button))throw Error("SSR hydration root missing")
    const r=await fetch("/app.wasm")
    if(!r.ok)throw Error("Wasm could not load")
    const app=await instantiateTern(await r.arrayBuffer(),()=>{},root,e=>{status.textContent=String(e)})
    if(token!==generation){app.dispose();return}
    active=app
    app.run()
  }catch(e){if(token===generation&&status){active?.dispose();active=null;if(button)button.disabled=true;status.textContent=String(e)}}
}
window.addEventListener("pagehide",()=>{
  generation++;active?.dispose();active=null
  if(button)button.disabled=true
  if(status)status.textContent="Server rendered"
})
window.addEventListener("pageshow",e=>{if(e.persisted)hydrate()})
hydrate()
