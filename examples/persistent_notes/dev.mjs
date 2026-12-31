// Explicit local development origin: fixed static assets plus exactly one
// contract route forwarded to a separately started local native backend.
import http from 'node:http'
import {readFile} from 'node:fs/promises'
const ui=new URL("./ui/",import.meta.url)
const port=Number(process.argv[2]??8098),backendPort=Number(process.argv[3]??8097)
if(!Number.isInteger(port)||!Number.isInteger(backendPort)||port<1024||port>65535||backendPort<1024||backendPort>65535||port===backendPort)throw Error("Invalid loopback ports")
const origin="http://127.0.0.1:"+port
const files=new Map([["/","index.html"],["/index.html","index.html"],["/style.css","style.css"],["/app.mjs","app.mjs"],["/app.wasm","app.wasm"],["/tern-host.mjs","tern-host.mjs"],["/contract-client.mjs","contract-client.mjs"],["/contracts.json","contracts.json"]])
const csp="default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'"
const mime={"html":"text/html; charset=utf-8","css":"text/css; charset=utf-8","mjs":"text/javascript; charset=utf-8","wasm":"application/wasm","json":"application/json"}
const assets=new Map()
for(const [route,name] of files){
 const bytes=await readFile(new URL(name,ui));if(bytes.length>2*1024*1024)throw Error("Static asset exceeds limit")
 assets.set(route,{bytes,type:mime[name.split(".").pop()]})
}
function respond(res,status,bytes,type="text/plain; charset=utf-8"){
 if(res.headersSent||res.destroyed)return
 res.writeHead(status,{"Content-Type":type,"Content-Length":bytes.length,"Cache-Control":"no-store","X-Content-Type-Options":"nosniff","Content-Security-Policy":csp,"Connection":"close"})
 res.end(bytes)
}
const server=http.createServer({maxHeaderSize:8192,requestTimeout:5000,headersTimeout:3000,keepAliveTimeout:1},async(req,res)=>{
 try{
  if(req.headers.origin&&req.headers.origin!==origin){respond(res,403,Buffer.from("Origin denied"));return}
  if(req.method==="GET"&&assets.has(req.url)){const a=assets.get(req.url);respond(res,200,a.bytes,a.type);return}
  if(!["POST","GET"].includes(req.method)||!/^\/notes\/(0|[1-9][0-9]{0,18})$/.test(req.url)){respond(res,404,Buffer.from("Not found"));return}
  const chunks=[];let size=0;
  if(req.method==="POST"){
   if(req.headers["transfer-encoding"]||req.headers["content-type"]!=="application/json"||!/^([1-9][0-9]{0,4})$/.test(req.headers["content-length"]??"")||Number(req.headers["content-length"])>16384){respond(res,400,Buffer.from("Invalid body framing"));return}
   const timer=setTimeout(()=>req.destroy(),3000)
   try{
    for await(const c of req){size+=c.length;if(size>16384){req.destroy();return}chunks.push(c)}
   }finally{clearTimeout(timer)}
   if(size!==Number(req.headers["content-length"])){respond(res,400,Buffer.from("Bad body length"));return}
  }else if(req.headers["transfer-encoding"]||!["0",undefined].includes(req.headers["content-length"])){
   respond(res,400,Buffer.from("GET body denied"));return
  }
  const controller=new AbortController(),deadline=setTimeout(()=>controller.abort(),5000)
  try{
   const upstream=await fetch("http://127.0.0.1:"+backendPort+req.url,{method:req.method,body:req.method==="POST"?Buffer.concat(chunks):undefined,headers:req.method==="POST"?{"Content-Type":"application/json",Accept:"application/json"}:{Accept:"application/json"},redirect:"error",signal:controller.signal})
   const reader=upstream.body.getReader(),out=[];let total=0
   try{while(true){const r=await reader.read();if(r.done)break;total+=r.value.length;if(total>65536){await reader.cancel();throw Error("oversized upstream")}out.push(Buffer.from(r.value))}}finally{reader.releaseLock()}
   const type=upstream.headers.get("content-type")==="application/json"?"application/json":"text/plain; charset=utf-8"
   respond(res,upstream.status,Buffer.concat(out),type)
  }finally{clearTimeout(deadline)}
 }catch{respond(res,502,Buffer.from("Upstream unavailable"))}
})
server.maxConnections=16
server.listen(port,"127.0.0.1",()=>console.log("TernScript local development origin "+origin))
process.on("SIGTERM",()=>server.close(()=>process.exit(0)))
