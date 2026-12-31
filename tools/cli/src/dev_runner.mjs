// Local development supervisor. Inputs are private snapshots created by CLI,
// not a public server configuration. No upstream address is accepted.
import http from "node:http";
import {readFile} from "node:fs/promises";
import {join} from "node:path";
import {spawn} from "node:child_process";
import {routeMedia,responseMedia,validateSsrCsp,validateHydrateCsp,HTML_TYPE,HYDRATE_ROUTE,JSON_TYPE} from "./dev_media.mjs";
const [assetsDir,exe,portStr,backendStr,parentStr,ssrCspArg,hydrateCspArg,gate]=process.argv.slice(2);
const ssrCsp=validateSsrCsp(ssrCspArg),hydrateCsp=validateHydrateCsp(hydrateCspArg);
function canonicalPort(s){const p=Number(s);if(!Number.isInteger(p)||p<1024||p>65535||String(p)!==s)throw Error("invalid dev port");return p}
const port=canonicalPort(portStr),backendPort=canonicalPort(backendStr),parent=Number(parentStr);
if(port===backendPort||!Number.isSafeInteger(parent)||parent<=1||process.ppid!==parent)throw Error("invalid dev supervisor");
if(process.env.TERN_ALLOW_LISTEN!==`127.0.0.1:${backendPort}`)throw Error("missing explicit listen grant");
// On Windows the CLI first assigns this process to a kill-on-close job.
// Do not spawn the native backend until that assignment succeeds.
if(process.platform==="win32"){
 if(gate!==join(assetsDir,"..","dev.ready"))throw Error("invalid Windows supervisor start gate");
 const until=Date.now()+10000;
 for(;;){
  try{if((await readFile(gate,"utf8"))!=="ready\n")throw Error("invalid Windows supervisor gate");break}
  catch(e){if(e.code!=="ENOENT"||Date.now()>=until)throw e;await new Promise(r=>setTimeout(r,25))}
 }
}else if(gate!==undefined){throw Error("unexpected supervisor gate")}

const origin=`http://127.0.0.1:${port}`,host=`127.0.0.1:${port}`;
const csp="default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'";
const limit=2*1024*1024;
const names={"index.html":"text/html; charset=utf-8","style.css":"text/css; charset=utf-8","app.mjs":"text/javascript; charset=utf-8","app.wasm":"application/wasm","tern-host.mjs":"text/javascript; charset=utf-8","contract-client.mjs":"text/javascript; charset=utf-8","contracts.json":"application/json"};
const assets=new Map();
for(const [name,type] of Object.entries(names)){
 try{const bytes=await readFile(join(assetsDir,name));if(bytes.length>limit)throw Error("dev asset too large");assets.set("/"+name,{bytes,type})}
 catch(e){if(name==="style.css"&&e.code==="ENOENT")continue;throw e}
}
assets.set("/",assets.get("/index.html"));
const contractBytes=assets.get("/contracts.json").bytes;
if(contractBytes.length>65536)throw Error("contract limit");
const contract=JSON.parse(contractBytes);
const routes=new Map();
if(contract.schemaVersion!==1||!Array.isArray(contract.endpoints)||contract.endpoints.length<1||contract.endpoints.length>16)throw Error("invalid dev contract");
for(const ep of contract.endpoints){
 if(ep.port!==backendPort||ep.status!==200||!["GET","POST"].includes(ep.method)||Object.hasOwn(ep,"authentication")||Object.hasOwn(ep,"transport")||typeof ep.path!=="string"||!/^\/(?:[A-Za-z0-9_-]+\/)+\{id\}$/.test(ep.path)||ep.path.length>134)throw Error("unsupported dev route");
 const prefix=ep.path.slice(0,-5),key=ep.method+" "+prefix;
 if(routes.has(key))throw Error("duplicate dev route");
 const media=routeMedia(ep);
 if(media===HYDRATE_ROUTE&&process.env.TERN_ALLOW_HYDRATE!=="loopback")throw Error("missing explicit hydration grant");
 routes.set(key,media);
}
const sockets=new Set(),active=new Set(),headerDeadlines=new Map(),seen=new WeakSet();
let child=null,server=null,stopping=false,childExited=false,started=false,ready=false,draining=false,watchdog=null,startup=null,stopTimer=null,drainTimer=null,exitCode=0;
function stop(code=0,message=""){
 if(stopping)return;
 stopping=true;exitCode=code;
 if(message)console.error("dev: "+message);
 clearInterval(watchdog);clearTimeout(startup);clearTimeout(drainTimer);
 for(const timer of headerDeadlines.values())clearTimeout(timer);
 headerDeadlines.clear();
 for(const c of active)c.abort();
 if(server)server.close();
 for(const socket of sockets)socket.destroy();
 if(child&&!childExited){
   child.kill("SIGTERM");
   stopTimer=setTimeout(()=>{if(!childExited)child.kill("SIGKILL")},1500);
 }else process.exit(exitCode);
}
process.once("SIGINT",()=>stop(0));
process.once("SIGTERM",()=>stop(0));
watchdog=setInterval(()=>{if(process.ppid!==parent)stop(1,"CLI parent exited")},250);
function respond(res,status,bytes=Buffer.alloc(0),type="text/plain; charset=utf-8",ssr=false,hydrate=false){
 if(res.headersSent||res.destroyed)return;
 // Header+body, no persistent client socket. Absolute output deadline.
 const timer=setTimeout(()=>res.destroy(),3000);
 res.once("finish",()=>clearTimeout(timer));res.once("close",()=>clearTimeout(timer));
 res.writeHead(status,{"Content-Type":type,"Content-Length":bytes.length,"Cache-Control":"no-store","X-Content-Type-Options":"nosniff","Content-Security-Policy":hydrate?hydrateCsp:ssr?ssrCsp:csp,"Cross-Origin-Resource-Policy":"same-origin","Referrer-Policy":"no-referrer","Connection":"close"});
 res.end(bytes);
}
function routeFor(req){
 const path=req.url;
 if(typeof path!=="string"||path.length>256||!["GET","POST"].includes(req.method))return false;
 const last=path.lastIndexOf("/");
 if(last<1)return false;
 const prefix=path.slice(0,last),id=path.slice(last+1);
 return /^(0|[1-9][0-9]{0,18})$/.test(id)&&BigInt(id)<=9223372036854775807n?routes.get(req.method+" "+prefix):false;
}
function headersOk(req){
 if(req.httpVersion!=="1.1"||req.rawHeaders.length>128)return false;
 const seenHeaders=new Set();
 for(let i=0;i<req.rawHeaders.length;i+=2){
   const key=req.rawHeaders[i].toLowerCase();
   if(seenHeaders.has(key))return false;seenHeaders.add(key);
 }
 return !["transfer-encoding","expect","upgrade"].some(k=>seenHeaders.has(k));
}
// Direct loopback HTTP socket, no redirect handling, environment proxy or
// forwarded session/credential headers. All bytes charged before buffering.
function upstream(req,body,signal,media){
 return new Promise((resolve,reject)=>{
  const headers={Accept:media===HTML_TYPE||media===HYDRATE_ROUTE?"text/html":JSON_TYPE};
  if(body){headers["Content-Type"]="application/json";headers["Content-Length"]=String(body.length)}
  const out=http.request({hostname:"127.0.0.1",port:backendPort,path:req.url,method:req.method,agent:false,headers,signal},async r=>{
   try{
    const render=responseMedia(r.statusCode,r.rawHeaders,media,ssrCsp,hydrateCsp);
    const chunks=[];let total=0;
    for await(const chunk of r){total+=chunk.length;if(total>65536){r.destroy();throw Error("upstream response too large")}chunks.push(chunk)}
    if(!r.complete)throw Error("incomplete upstream response");
    resolve({status:r.statusCode,bytes:Buffer.concat(chunks,total),...render})
   }catch(e){r.destroy();reject(e)}
  });
  out.once("error",reject);
  out.end(body)
 })
}
async function request(req,res){
 const timer=headerDeadlines.get(req.socket);clearTimeout(timer);headerDeadlines.delete(req.socket);
 if(stopping||draining||seen.has(req.socket)){req.socket.destroy();return}
 seen.add(req.socket);
 try{
  if(!headersOk(req)){respond(res,400);return}
  const site=req.headers["sec-fetch-site"];
  // Browsers can issue cross-origin GETs without an Origin header; the
  // unforgeable-by-page fetch metadata rejects cross-site and cross-port requests.
  if(req.headers.host!==host||(req.headers.origin!==undefined&&req.headers.origin!==origin)||(req.method==="POST"&&req.headers.origin!==origin)||(site!==undefined&&!["same-origin","none"].includes(site))){respond(res,403);return}
  // GET with body is never allowed, including static assets.
  if(req.method==="GET"&&![undefined,"0"].includes(req.headers["content-length"])){respond(res,400);return}
  if(req.method==="GET"&&assets.has(req.url)){const a=assets.get(req.url);respond(res,200,a.bytes,a.type);return}
  const media=routeFor(req);
  if(!media){respond(res,404);return}
  let body;
  if(req.method==="POST"){
   const length=req.headers["content-length"];
   if(req.headers["content-type"]!=="application/json"||!/^([1-9][0-9]{0,4})$/.test(length??"")||Number(length)>16384){respond(res,400);return}
   const chunks=[];let total=0;const bodyTimer=setTimeout(()=>req.destroy(),3000);
   try{
    for await(const c of req){total+=c.length;if(total>16384){req.destroy();return}chunks.push(c)}
   }finally{clearTimeout(bodyTimer)}
   if(total!==Number(length)){respond(res,400);return}
   body=Buffer.concat(chunks,total)
  }
  const controller=new AbortController();active.add(controller);
  const deadline=setTimeout(()=>controller.abort(),5000);
  const lost=()=>{if(!res.writableFinished)controller.abort()};
  res.once("close",lost);
  try{
   const result=await upstream(req,body,controller.signal,media);
   respond(res,result.status,result.bytes,result.type,result.ssr,result.hydrate)
  }finally{clearTimeout(deadline);active.delete(controller);res.removeListener("close",lost)}
 }catch{respond(res,502)}
}
function launchProxy(){
 if(started||stopping)return;started=true;clearTimeout(startup);
 server=http.createServer({maxHeaderSize:8192,requestTimeout:5000,headersTimeout:3000,keepAliveTimeout:1,connectionsCheckingInterval:1000},request);
 server.maxConnections=16;
 server.on("connection",socket=>{
   sockets.add(socket);
   headerDeadlines.set(socket,setTimeout(()=>socket.destroy(),3000));
   socket.once("close",()=>{sockets.delete(socket);clearTimeout(headerDeadlines.get(socket));headerDeadlines.delete(socket)});
 });
 server.on("checkContinue",(req,res)=>respond(res,417));
 server.on("checkExpectation",(req,res)=>respond(res,417));
 server.on("upgrade",(_req,socket)=>socket.destroy());
 server.on("clientError",(_err,socket)=>socket.destroy());
 server.on("error",()=>stop(1,"cannot bind or serve the dev origin"));
 server.listen(port,"127.0.0.1",()=>{if(!stopping){ready=true;console.log("TernScript dev ready "+origin)}});
}
child=spawn(exe,[],{stdio:["ignore","inherit","pipe"],env:process.env});
child.on("error",()=>{childExited=true;stop(1,"cannot start backend")});
child.on("exit",(code,signal)=>{
 childExited=true;clearTimeout(stopTimer);
 if(stopping)process.exit(exitCode);
 if(code!==0||!ready){stop(1,"backend failed or exited before readiness");return}
 // On normal connection-cap exhaustion, finish any already accepted proxy
 // response (the backend's TCP buffer may still be readable), then exit.
 draining=true;
 drainTimer=setTimeout(()=>stop(1,"backend exited; proxy drain deadline"),6000);
 server.close(()=>stop(0,"backend exited; restart dev to continue"));
});
let stderrTail="";
const marker=`TernWeb typed JSON listening on 127.0.0.1:${backendPort};`;
child.stderr.on("data",data=>{
 process.stderr.write(data);
 if(!started){stderrTail=(stderrTail+data.toString()).slice(-4096);if(stderrTail.includes(marker))launchProxy()}
});
startup=setTimeout(()=>stop(1,"backend did not announce readiness"),8000);
