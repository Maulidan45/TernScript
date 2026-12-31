import assert from 'node:assert/strict'
import fs from 'node:fs'
import {createContractClient,conforms} from '../targets/web/contract-client.mjs'
const [schemaPath,origin]=process.argv.slice(2)
const contract=JSON.parse(fs.readFileSync(schemaPath,'utf8'))
const client=createContractClient(contract,origin)
const res=await client.call(0,42,{quantity:3,price:1.25,active:true})
assert.deepEqual(res,{id:42,quantity:3,total:2.5,active:true,label:'TernScript 🌊'})
await assert.rejects(client.call(0,42,{quantity:3.5,price:1,active:false}),/schema/)
await assert.rejects(client.call(0,42,{quantity:3,price:1,active:false,extra:1}),/schema/)
await assert.rejects(client.call(0,9223372036854775807,{quantity:3,price:1,active:false}),/Unsafe/)
const bigint=await client.call(0,7n,{quantity:3,price:1,active:false})
assert.equal(bigint.id,7)
assert.equal(conforms({type:'integer',minimum:-9223372036854775808,maximum:9223372036854775807},9007199254740992),false)
const fake=createContractClient(contract,origin,async()=>new Response(JSON.stringify({id:'bad'}),{headers:{'content-type':'application/json'}}))
await assert.rejects(fake.call(0,1,{quantity:3,price:1,active:false}),/Response does not conform/)
const oversize=createContractClient(contract,origin,async()=>new Response('x'.repeat(65537),{headers:{'content-type':'application/json'}}))
await assert.rejects(oversize.call(0,1,{quantity:3,price:1,active:false}),/size limit/)
console.log('Contract client PASS: two real HTTP POSTs, request/response validation, BigInt path, JS precision and stream budget.')
