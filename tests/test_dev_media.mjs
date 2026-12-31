import assert from "node:assert/strict";
import {routeMedia,responseMedia,validateSsrCsp,HTML_TYPE,JSON_TYPE,PLAIN_TYPE} from "../tools/cli/src/dev_media.mjs";
import {createHash} from "node:crypto";
import {readFileSync} from "node:fs";
const hash=createHash("sha256").update(readFileSync(new URL("../runtime/json/src/page.css",import.meta.url))).digest("base64");
const csp="default-src 'none'; style-src 'sha256-"+hash+"'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";
const htmlEp={method:"GET",contentType:"text/html",requestBody:null,response:{type:"string"}};
let checks=0;
const eq=(a,b)=>{assert.deepEqual(a,b);checks++};
const refuse=fn=>{assert.throws(fn);checks++};
eq(validateSsrCsp(csp),csp);
eq(routeMedia({method:"GET"}),JSON_TYPE);
eq(routeMedia({method:"POST",contentType:"application/json"}),JSON_TYPE);
eq(routeMedia(htmlEp),HTML_TYPE);
for(const bad of [null,{...htmlEp,contentType:"text/xml"},{...htmlEp,contentType:null},{...htmlEp,method:"POST"},{...htmlEp,requestBody:{}},{...htmlEp,response:{type:"integer"}},{...htmlEp,response:{type:"string",extra:1}},{...htmlEp,response:null}])refuse(()=>routeMedia(bad));
for(const bad of ["",csp+"\r\nX-Unsafe: yes",csp.replace("frame-ancestors 'none'","frame-ancestors *"),csp.replace("sha256-","sha512-"),csp.replace(hash,"bad"),undefined,1])refuse(()=>validateSsrCsp(bad));
const htmlHeaders=["Content-Type",HTML_TYPE,"Content-Security-Policy",csp];
eq(responseMedia(200,htmlHeaders,HTML_TYPE,csp),{type:HTML_TYPE,ssr:true});
eq(responseMedia(200,["Content-Type",JSON_TYPE],JSON_TYPE,csp),{type:JSON_TYPE,ssr:false});
eq(responseMedia(400,["Content-Type",PLAIN_TYPE],HTML_TYPE,csp),{type:PLAIN_TYPE,ssr:false});
eq(responseMedia(500,["content-type",PLAIN_TYPE],JSON_TYPE,csp),{type:PLAIN_TYPE,ssr:false});
for(const [status,h,route] of [
 [200,htmlHeaders,JSON_TYPE],[200,["Content-Type",JSON_TYPE],HTML_TYPE],
 [200,["Content-Type",HTML_TYPE],HTML_TYPE],
 [200,["Content-Type",HTML_TYPE,"Content-Security-Policy","default-src *"],HTML_TYPE],
 [200,[...htmlHeaders,"content-type",HTML_TYPE],HTML_TYPE],
 [200,[...htmlHeaders,"content-security-policy",csp],HTML_TYPE],
 [200,["Content-Type",HTML_TYPE.toUpperCase(),"Content-Security-Policy",csp],HTML_TYPE],
 [200,["Content-Type",JSON_TYPE,"Content-Type",JSON_TYPE],JSON_TYPE],
 [200,["Content-Type",PLAIN_TYPE],JSON_TYPE],
 [200,["Content-Type",JSON_TYPE],PLAIN_TYPE],
 [200,[],JSON_TYPE],
 [200,[1,JSON_TYPE],JSON_TYPE],
 [200,["Content-Type"],JSON_TYPE],
 [200,Array(130).fill("x"),JSON_TYPE],
 [201,htmlHeaders,HTML_TYPE],[204,htmlHeaders,HTML_TYPE],[301,htmlHeaders,HTML_TYPE],
 [302,["Content-Type",JSON_TYPE],JSON_TYPE],[500,htmlHeaders,HTML_TYPE],
 [400,["Content-Type",JSON_TYPE],JSON_TYPE],[99,htmlHeaders,HTML_TYPE],[600,htmlHeaders,HTML_TYPE],
])refuse(()=>responseMedia(status,h,route,csp));
console.log("PASS "+checks+" dev route media/CSP/status checks including forged upstream header rejection");
