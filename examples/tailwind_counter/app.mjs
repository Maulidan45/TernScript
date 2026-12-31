import {instantiateTern} from "./tern-host.mjs";
const root=document.getElementById("root");
const error=document.getElementById("error");
try{
  const response=await fetch("./app.wasm");
  if(!response.ok)throw new Error("Wasm could not load");
  const app=await instantiateTern(await response.arrayBuffer(),()=>{},root,e=>{error.textContent=String(e)});
  app.run();
  window.addEventListener("pagehide",()=>app.dispose(),{once:true});
}catch(e){error.textContent=String(e)}
