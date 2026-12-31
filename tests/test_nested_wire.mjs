import fs from 'node:fs'
import assert from 'node:assert/strict'
import {instantiateTern} from '../targets/wasm/tern-host.mjs'
import {createContractClient,parseContractJson} from '../targets/web/contract-client.mjs'
const [file,contractFile,origin]=process.argv.slice(2)
const bytes=fs.readFileSync(file),contract=JSON.parse(fs.readFileSync(contractFile,'utf8'))
const grant={origin,contract,aliases:{nested:0},clientFactory:createContractClient}
const output=[],errors=[]
const app=await instantiateTern(bytes,v=>output.push(v),null,e=>errors.push(e),grant)
app.run()
const expected="0\n42\n6\nnone\n1.25\n0\n43\n9\ntrue\n0\n"
const end=Date.now()+5000
while(output.join("")!==expected&&Date.now()<end){await new Promise(r=>setTimeout(r,10));if(errors.length)throw errors[0]}
assert.equal(output.join(""),expected);assert.deepEqual(errors,[]);app.dispose()
// Tamper compiler-embedded metadata word count in same-length Wasm bytes.
const old=Buffer.from('"requestWords":13')
let found=bytes.indexOf(old)
if(found<0){
 const m=/"requestWords":([0-9]+)/.exec(bytes.toString('latin1'));assert(m)
 const a=Buffer.from(m[0]),b=Buffer.from('"requestWords":'+String(Number(m[1])+1))
 assert.equal(a.length,b.length);found=bytes.indexOf(a);b.copy(bytes,found)
}else Buffer.from('"requestWords":14').copy(bytes,found)
await assert.rejects(instantiateTern(bytes,()=>{},null,console.error,grant),/word layout mismatch/)
const int={type:"integer",minimum:-9223372036854775808,maximum:9223372036854775807}
for(const bad of ["1.0","1e0","9007199254740991.1","9007199254740993","01","1e999"])assert.throws(()=>parseContractJson(bad,int))
assert.equal(parseContractJson("1e0",{type:"number"}),1)
assert.equal(parseContractJson("-9007199254740991",int),-9007199254740991)
const obj={type:"object",properties:{p:{type:"object",properties:{x:int},required:["x"],additionalProperties:false}},required:["p"],additionalProperties:false}
assert.throws(()=>parseContractJson('{"p":{"x":1,"x":2}}',obj),/duplicate/)
assert.throws(()=>parseContractJson('{"p":{"x":1,"\\u0078":2}}',obj),/duplicate/)
assert.throws(()=>parseContractJson('{"p":{"x":1.0}}',obj),/schema/)
assert.deepEqual(parseContractJson('{"p":{"x":2}}',obj),{p:{x:2}})
assert.throws(()=>parseContractJson('"\\ud800"',{type:"string"}))
assert.equal(parseContractJson('"\\ud83c\\udf0a"',{type:"string"}),"🌊")
console.log("Nested Wasm ABI + strict JS parser PASS: actual two POSTs, both variant tags, zero-length array, mixed numeric/bool, duplicate/precision/ABI tamper rejected.")
