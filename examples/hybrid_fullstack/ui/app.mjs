import {instantiateTern} from "./tern-host.mjs";
import {createContractClient} from "./contract-client.mjs";
const response=await fetch("/contracts.json");
if(!response.ok)throw new Error("Contract not available");
const contract=await response.json();
const wasm=await fetch("/app.wasm");
if(!wasm.ok)throw new Error("Wasm not available");
const app=await instantiateTern(await wasm.arrayBuffer(),console.log,document.getElementById("root"),console.error,{origin:location.origin,contract,aliases:{write:0,read:1},clientFactory:createContractClient});
app.run();
window.addEventListener("pagehide",()=>app.dispose());
// A back/forward cached page had its owner registry disposed on pagehide.
// Reload the local document if the browser restores that disposed instance.
window.addEventListener("pageshow",event=>{if(event.persisted)location.reload()});
