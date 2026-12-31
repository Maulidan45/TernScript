import fs from 'node:fs'
import assert from 'node:assert/strict'
import {instantiateTern} from '../targets/wasm/tern-host.mjs'
import {createContractClient} from '../targets/web/contract-client.mjs'
const [file,contractFile,origin,alias,expected]=process.argv.slice(2)
const contract=JSON.parse(fs.readFileSync(contractFile,'utf8')),out=[],errors=[]
const app=await instantiateTern(fs.readFileSync(file),v=>out.push(v),null,e=>errors.push(e),{origin,contract,aliases:{[alias]:0},clientFactory:createContractClient})
app.run()
const end=Date.now()+3000
while(out.join("")!==expected&&Date.now()<end)await new Promise(r=>setTimeout(r,10))
assert.equal(out.join(""),expected);assert.deepEqual(errors,[])
app.dispose()
