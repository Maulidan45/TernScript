import assert from "node:assert/strict"
import {routeMedia,responseMedia,validateSsrCsp,validateHydrateCsp,HTML_TYPE,HYDRATE_ROUTE,JSON_TYPE,PLAIN_TYPE} from "../tools/cli/src/dev_media.mjs"
import {createHash} from "node:crypto"
import {readFileSync} from "node:fs"
const hash=createHash("sha256").update(readFileSync(new URL("../runtime/json/src/page.css",import.meta.url))).digest("base64")
const ssr="default-src 'none'; style-src 'sha256-"+hash+"'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
const hydrate="default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'sha256-"+hash+"'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
const base={method:"GET",contentType:"text/html",requestBody:null,response:{type:"string"}},ep={...base,hydration:"wasm"}
let n=0
const eq=(a,b)=>{assert.deepEqual(a,b);n++},deny=fn=>{assert.throws(fn);n++}
eq(validateSsrCsp(ssr),ssr);eq(validateHydrateCsp(hydrate),hydrate)
eq(routeMedia(base),HTML_TYPE);eq(routeMedia(ep),HYDRATE_ROUTE)
for(const bad of [{...ep,hydration:false},{...ep,hydration:"other"},{...ep,contentType:"application/json"},{...ep,contentType:null},{...ep,method:"POST"},{...ep,requestBody:{}},{...ep,response:{type:"integer"}},{...ep,response:{type:"string",extra:1}}])deny(()=>routeMedia(bad))
const h=["Content-Type",HTML_TYPE,"Content-Security-Policy",hydrate],old=["Content-Type",HTML_TYPE,"Content-Security-Policy",ssr]
eq(responseMedia(200,h,HYDRATE_ROUTE,ssr,hydrate),{type:HTML_TYPE,ssr:false,hydrate:true})
eq(responseMedia(200,old,HTML_TYPE,ssr,hydrate),{type:HTML_TYPE,ssr:true})
eq(responseMedia(200,["Content-Type",JSON_TYPE],JSON_TYPE,ssr,hydrate),{type:JSON_TYPE,ssr:false})
eq(responseMedia(500,["Content-Type",PLAIN_TYPE],HYDRATE_ROUTE,ssr,hydrate),{type:PLAIN_TYPE,ssr:false})
for(const bad of [ssr,hydrate+"\r\nX-Unsafe: yes",hydrate.replace("'self' 'wasm-unsafe-eval'","*"),hydrate.replace("'self' 'wasm-unsafe-eval'","'self' 'unsafe-inline'"),hydrate.replace("connect-src 'self'","connect-src *"),hydrate.replace("frame-ancestors 'none'","frame-ancestors *")])deny(()=>validateHydrateCsp(bad))
for(const [status,headers,route] of [
 [200,old,HYDRATE_ROUTE],[200,h,HTML_TYPE],[200,h,JSON_TYPE],[200,["Content-Type",HTML_TYPE],HYDRATE_ROUTE],
 [200,[...h,"content-security-policy",hydrate],HYDRATE_ROUTE],[200,[...h,"content-type",HTML_TYPE],HYDRATE_ROUTE],
 [200,["Content-Type",JSON_TYPE],HYDRATE_ROUTE],[200,["Content-Type",HTML_TYPE,"Content-Security-Policy","default-src *"],HYDRATE_ROUTE],
 [302,h,HYDRATE_ROUTE],[500,h,HYDRATE_ROUTE],[200,h,"untrusted"]
])deny(()=>responseMedia(status,headers,route,ssr,hydrate))
console.log("PASS "+n+" hydration route/CSP/status/reflection separation checks")
