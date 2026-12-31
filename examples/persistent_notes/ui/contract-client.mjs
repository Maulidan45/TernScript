// Browser/Node host helper for compiler-generated TernScript contract schemas.
// JavaScript JSON numbers cannot exactly represent all signed 64-bit Tern Int values.
const LIMIT=65536
const own=(obj,k)=>Object.prototype.hasOwnProperty.call(obj,k)
export function conforms(schema,value,depth=0) {
  if (!schema || depth>32) return false
  if (schema.anyOf) return schema.anyOf.some(s=>conforms(s,value,depth+1))
  if (schema.oneOf) return schema.oneOf.filter(s=>conforms(s,value,depth+1)).length===1
  switch(schema.type) {
    case 'integer': return Number.isSafeInteger(value)&&value>=schema.minimum&&value<=schema.maximum
    case 'number': return typeof value==='number'&&Number.isFinite(value)
    case 'boolean':return typeof value==='boolean'
    case 'string':return typeof value==='string'
    case 'null':return value===null
    case 'array':return Array.isArray(value)&&value.length>=schema.minItems&&value.length<=schema.maxItems&&Array.from(value).every(v=>conforms(schema.items,v,depth+1))
    case 'object':{
      if(value===null || typeof value!=='object' || Array.isArray(value))return false
      const proto=Object.getPrototypeOf(value)
      if(proto!==Object.prototype && proto!==null)return false
      const keys=Object.keys(value)
      if(keys.some(k=>!own(schema.properties,k)))return false
      return schema.required.every(k=>own(value,k)&&conforms(schema.properties[k],value[k],depth+1))
    }
    default:return false
  }
}
// Keep numeric lexemes until schema validation, so an unsafe or fractional
// source token cannot round into a seemingly valid JavaScript Int. Reject duplicate
// keys at every depth instead of silently accepting JSON.parse's last-key-wins.
class NumericToken {
  constructor(raw){this.raw=raw;this.value=Number(raw);if(!Number.isFinite(this.value))throw new TypeError("Nonfinite JSON number")}
}
function wellFormedString(s){
  for(let i=0;i<s.length;i++){
    const c=s.charCodeAt(i)
    if(c>=0xd800&&c<=0xdbff){const d=s.charCodeAt(++i);if(!(d>=0xdc00&&d<=0xdfff))return false}
    else if(c>=0xdc00&&c<=0xdfff)return false
  }
  return true
}
function parseStrict(text){
  if(typeof text!=="string"||text.length>65536)throw new TypeError("Invalid JSON size")
  let i=0,nodes=8192
  const fail=()=>{throw new TypeError("Invalid or duplicate JSON")}
  const ws=()=>{while(i<text.length&&(" \t\r\n".includes(text[i])))i++}
  function str(){
    if(text[i++]!=='"')fail()
    const start=i-1
    while(i<text.length){
      const c=text[i++]
      if(c==='"'){let s;try{s=JSON.parse(text.slice(start,i))}catch{fail()}if(!wellFormedString(s))fail();return s}
      if(c==="\\"){if(i===text.length)fail();i++}
      else if(c.charCodeAt(0)<32)fail()
    }
    fail()
  }
  function value(depth){
    if(depth>32||--nodes<0)fail()
    ws()
    if(text[i]==='"')return str()
    if(text[i]==="{"){
      i++;ws();const out=Object.create(null);let fields=0
      if(text[i]==="}"){i++;return out}
      while(true){
        ws();const key=str();if(++fields>128||own(out,key))fail()
        ws();if(text[i++]!==":")fail()
        out[key]=value(depth+1);ws()
        if(text[i]==="}"){i++;return out}
        if(text[i++]!==",")fail()
      }
    }
    if(text[i]==="["){
      i++;ws();const out=[]
      if(text[i]==="]"){i++;return out}
      while(true){
        if(out.length>=1024)fail()
        out.push(value(depth+1));ws()
        if(text[i]==="]"){i++;return out}
        if(text[i++]!==",")fail()
      }
    }
    for(const [token,v] of [["true",true],["false",false],["null",null]]){
      if(text.startsWith(token,i)){i+=token.length;return v}
    }
    const match=/^-?(?:0|[1-9][0-9]*)(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?/.exec(text.slice(i))
    if(!match)fail()
    i+=match[0].length;return new NumericToken(match[0])
  }
  const out=value(0);ws();if(i!==text.length)fail();return out
}
export function parseContractJson(text,schema){
  function decode(s,v,depth=0){
    const error=()=>{throw new TypeError("Response does not conform to TernScript schema (including safe JS integers)")}
    if(!s||depth>32)error()
    if(s.anyOf||s.oneOf){
      const valid=[]
      for(const branch of s.anyOf??s.oneOf){try{valid.push(decode(branch,v,depth+1))}catch{}}
      if(s.oneOf?valid.length!==1:valid.length===0)error()
      return valid[0]
    }
    switch(s.type){
      case "integer":
        if(!(v instanceof NumericToken)||!/^[-]?(?:0|[1-9][0-9]*)$/.test(v.raw)||!Number.isSafeInteger(v.value)||v.value<s.minimum||v.value>s.maximum)error()
        return v.value
      case "number":if(!(v instanceof NumericToken))error();return v.value
      case "boolean":if(typeof v!=="boolean")error();return v
      case "string":if(typeof v!=="string")error();return v
      case "null":if(v!==null)error();return null
      case "array":
        if(!Array.isArray(v)||v.length<s.minItems||v.length>s.maxItems)error()
        return v.map(x=>decode(s.items,x,depth+1))
      case "object":
        if(v===null||typeof v!=="object"||Object.getPrototypeOf(v)!==null||Object.keys(v).length!==s.required.length||!s.required.every(k=>own(v,k)))error()
        return Object.fromEntries(s.required.map(k=>[k,decode(s.properties[k],v[k],depth+1)]))
      default:error()
    }
  }
  return decode(schema,parseStrict(text))
}
function pathId(id) {
  if(typeof id==='number'&&!Number.isSafeInteger(id))throw new TypeError('Unsafe integer id; use bigint or canonical decimal string')
  if(!['number','bigint','string'].includes(typeof id))throw new TypeError('Invalid path id')
  const text=String(id)
  if(!/^(0|[1-9][0-9]{0,18})$/.test(text)||BigInt(text)>9223372036854775807n)throw new TypeError('Invalid path id')
  return text
}
async function readBounded(response) {
  const reader=response.body?.getReader()
  if(!reader)throw new Error('Missing response body')
  let total=0
  const chunks=[]
  try{
    while(true){
      const {done,value}=await reader.read()
      if(done)break
      total+=value.byteLength
      if(total>LIMIT){await reader.cancel();throw new Error('Response exceeds contract size limit')}
      chunks.push(value)
    }
  }finally{reader.releaseLock()}
  const bytes=new Uint8Array(total)
  let offset=0
  for(const chunk of chunks){bytes.set(chunk,offset);offset+=chunk.byteLength}
  return new TextDecoder('utf-8',{fatal:true}).decode(bytes)
}
export function createContractClient(contract,baseURL,fetchImpl=globalThis.fetch) {
  if(contract?.schemaVersion!==1||!Array.isArray(contract.endpoints))throw new TypeError('Unsupported TernScript contract')
  const base=new URL(baseURL)
  if(!['http:','https:'].includes(base.protocol)||base.username||base.password)throw new TypeError('Invalid explicit API origin')
  return {
    async call(index,id,body,externalSignal=null) {
      const endpoint=contract.endpoints[index]
      if(endpoint && Object.hasOwn(endpoint,"contentType") && endpoint.contentType!=="application/json")throw new TypeError("HTML or non-JSON contracts require a separate browser navigation")
      if(endpoint && Object.hasOwn(endpoint,"transport") && (endpoint.transport!=="https"||base.protocol!=="https:"))throw new TypeError("HTTPS contract requires HTTPS origin")
      if(endpoint && Object.hasOwn(endpoint,"authentication"))throw new TypeError("Operator authentication requires a server-side gateway")
      if(!endpoint||!['GET','POST'].includes(endpoint.method)||!/^\/(?:[A-Za-z0-9._~-]+\/)*[A-Za-z0-9._~-]+\/\{id\}$/.test(endpoint.path)||
          endpoint.path.split('/').some(s=>s==='.'||s==='..'))throw new TypeError('Invalid endpoint')
      const url=new URL(endpoint.path.replace('{id}',pathId(id)),base.origin)
      const options={method:endpoint.method,redirect:'error',credentials:'same-origin',headers:{Accept:'application/json'}}
      if(endpoint.method==='POST'){
        if(!conforms(endpoint.requestBody,body))throw new TypeError('Request does not conform to TernScript schema')
        options.body=JSON.stringify(body)
        if(new TextEncoder().encode(options.body).byteLength>16384)throw new TypeError('Request exceeds contract size limit')
        options.headers['Content-Type']='application/json'
      }else if(body!==undefined){throw new TypeError('GET does not accept a body')}
      const controller=new AbortController()
      options.signal=controller.signal
      const abort=()=>controller.abort()
      if(externalSignal?.aborted)abort()
      else externalSignal?.addEventListener("abort",abort,{once:true})
      const timer=setTimeout(()=>controller.abort(),5000)
      try {
        const response=await fetchImpl(url,options)
        if(response.status!==endpoint.status){await response.body?.cancel();throw new Error('HTTP '+response.status)}
        if(response.headers.get('content-type')?.split(';')[0]!=='application/json'){await response.body?.cancel();throw new Error('Unexpected content type')}
        return parseContractJson(await readBounded(response),endpoint.response)
      }finally{clearTimeout(timer);externalSignal?.removeEventListener("abort",abort)}
    }
  }
}
