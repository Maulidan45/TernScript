// Private dev supervisor media policy, not a browser-served asset.
// Contract endpoints are generated/validated by the compiler and rechecked.
export const HTML_TYPE="text/html; charset=utf-8";
export const HYDRATE_ROUTE="tern-hydrated-html";
export const JSON_TYPE="application/json";
export const PLAIN_TYPE="text/plain; charset=utf-8";
export function validateSsrCsp(value){
 if(typeof value!=="string"||!/^default-src 'none'; style-src 'sha256-[A-Za-z0-9+/]{43}='; base-uri 'none'; form-action 'none'; frame-ancestors 'none'$/.test(value))
  throw Error("invalid fixed SSR policy");
 return value;
}
export function validateHydrateCsp(value){
 if(typeof value!=="string"||!/^default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'sha256-[A-Za-z0-9+/]{43}='; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'$/.test(value))
  throw Error("invalid fixed hydration policy");
 return value;
}
export function routeMedia(ep){
 if(!ep||typeof ep!=="object")throw Error("invalid dev endpoint");
 const hydrated=Object.hasOwn(ep,"hydration");
 if(hydrated&&(ep.hydration!=="wasm"||ep.contentType!=="text/html"))throw Error("unsupported hydration route");
 if(!Object.hasOwn(ep,"contentType")||ep.contentType===JSON_TYPE)return JSON_TYPE;
 if(ep.contentType==="text/html"&&ep.method==="GET"&&ep.requestBody===null&&
    ep.response&&Object.keys(ep.response).length===1&&ep.response.type==="string")return hydrated?HYDRATE_ROUTE:HTML_TYPE;
 throw Error("unsupported dev route media");
}
// Treat upstream headers as untrusted transport data. The response type and
// CSP are selected by the known route, never forwarded from arbitrary headers.
export function responseMedia(status,rawHeaders,requested,ssrCsp,hydrateCsp){
 if(![JSON_TYPE,HTML_TYPE,HYDRATE_ROUTE].includes(requested))throw Error("invalid requested media");
 if(!Number.isInteger(status)||(status!==200&&(status<400||status>599)))throw Error("unexpected upstream status");
 if(!Array.isArray(rawHeaders)||rawHeaders.length%2!==0||rawHeaders.length>128)throw Error("invalid upstream headers");
 let type,csp;
 for(let i=0;i<rawHeaders.length;i+=2){
  if(typeof rawHeaders[i]!=="string"||typeof rawHeaders[i+1]!=="string")throw Error("invalid upstream header");
  const name=rawHeaders[i].toLowerCase(),value=rawHeaders[i+1];
  if(name==="content-type"){
   if(type!==undefined)throw Error("duplicate upstream content type");
   type=value;
  }else if(name==="content-security-policy"){
   if(csp!==undefined)throw Error("duplicate upstream CSP");
   csp=value;
  }
 }
 if(status!==200){
  if(type!==PLAIN_TYPE)throw Error("unexpected upstream error media");
  return {type:PLAIN_TYPE,ssr:false};
 }
 if(requested===HYDRATE_ROUTE){
  if(type!==HTML_TYPE||csp!==validateHydrateCsp(hydrateCsp))throw Error("unexpected upstream hydration media or policy");
  return {type:HTML_TYPE,ssr:false,hydrate:true};
 }
 if(type!==requested)throw Error("unexpected upstream response media");
 if(requested===HTML_TYPE){
  if(csp!==validateSsrCsp(ssrCsp))throw Error("unexpected upstream SSR policy");
  return {type:HTML_TYPE,ssr:true};
 }
 return {type:JSON_TYPE,ssr:false};
}
