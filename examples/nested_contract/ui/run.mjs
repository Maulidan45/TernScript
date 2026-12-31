import {readFile} from 'node:fs/promises'
import {instantiateTern} from '../../../targets/wasm/tern-host.mjs'
import {createContractClient} from '../../../targets/web/contract-client.mjs'
const bytes=await readFile(new URL('./app.wasm',import.meta.url))
const contract=JSON.parse(await readFile(new URL('./contracts.json',import.meta.url),'utf8'))
let output='',error=null
const app=await instantiateTern(bytes,v=>{output+=v;process.stdout.write(v)},null,e=>{error=e},{origin:'http://127.0.0.1:8095',contract,aliases:{nested:0},clientFactory:createContractClient})
app.run()
const expected='0\n42\n6\nnone\n1.25\n0\n43\n9\ntrue\n0\n'
const expires=Date.now()+8000
try {
  while(output!==expected&&!error&&Date.now()<expires)await new Promise(r=>setTimeout(r,20))
  if(error)throw error
  if(output!==expected)throw Error('Example did not complete both typed callbacks')
}finally{app.dispose()}
