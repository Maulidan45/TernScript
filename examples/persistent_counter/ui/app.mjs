import {instantiateTern} from "./tern-host.mjs"
import {createContractClient} from "./contract-client.mjs"
const root=document.getElementById("root")
try {
  const contract=await (await fetch("./contracts.json",{redirect:"error"})).json()
  const wasm=await (await fetch("./app.wasm",{redirect:"error"})).arrayBuffer()
  const app=await instantiateTern(wasm,console.log,root,e=>{console.error(e);const status=document.getElementById("status");if(status)status.textContent="Invalid input or runtime error"},{origin:location.origin,contract,aliases:{counter:0},clientFactory:createContractClient})
  app.run()
  window.addEventListener("pagehide",()=>app.dispose(),{once:true})
}catch(e){root.textContent="Unable to start TernScript application";console.error(e)}
