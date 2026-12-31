import fs from 'node:fs'
import assert from 'node:assert/strict'
import {instantiateTern} from '../targets/wasm/tern-host.mjs'
import {createContractClient} from '../targets/web/contract-client.mjs'
const [file,contractFile,origin]=process.argv.slice(2)
const bytes=fs.readFileSync(file),contract=JSON.parse(fs.readFileSync(contractFile,'utf8'))
const grant={origin,contract,aliases:{nested:0},clientFactory:createContractClient}
const output=[],errors=[]
const app=await instantiateTern(bytes,v=>output.push(v),null,e=>errors.push(e),grant)
app.run()
const expected="0\n4\nnone\nempty\n2\n0\n30\ntrue\n"
const end=Date.now()+10000
while(output.join("")!==expected&&Date.now()<end){await new Promise(r=>setTimeout(r,10));if(errors.length)throw errors[0]}
assert.equal(output.join(""),expected);assert.deepEqual(errors,[]);app.dispose()
const meta=/"requestWords":([0-9]+)/.exec(bytes.toString('latin1'));assert(meta)
const from=Buffer.from(meta[0]),to=Buffer.from('"requestWords":'+String(Number(meta[1])+1))
assert.equal(from.length,to.length);to.copy(bytes,bytes.indexOf(from))
await assert.rejects(instantiateTern(bytes,()=>{},null,console.error,grant),/word layout mismatch/)
console.log("Direct nested typed JSON/Wasm: two real POSTs, inactive variants, zero arrays, metadata tamper rejected")
