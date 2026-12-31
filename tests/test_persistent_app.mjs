import assert from 'node:assert/strict'
import fs from 'node:fs'
import {createContractClient} from '../targets/web/contract-client.mjs'
const [schemaPath,origin,expectedRaw,deltaRaw]=process.argv.slice(2)
const client=createContractClient(JSON.parse(fs.readFileSync(schemaPath,'utf8')),origin)
await assert.rejects(client.call(0,42,{delta:1.5}),/schema/)
const result=await client.call(0,42,{delta:Number(deltaRaw)})
assert.deepEqual(result,{id:42,value:Number(expectedRaw)})
console.log('Native persistent API returned',JSON.stringify(result))
