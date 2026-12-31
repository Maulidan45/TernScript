import {instantiateTern} from '/tern-host.mjs';
const error=document.querySelector('#error');
const wasm=await fetch('/app.wasm');
const app=await instantiateTern(await wasm.arrayBuffer(),()=>{},document.querySelector('#root'),e=>{error.textContent=String(e)});
app.run();
window.addEventListener('pagehide',()=>app.dispose(),{once:true});
document.querySelector('#api').addEventListener('submit',async e=>{
 e.preventDefault();
 const result=document.querySelector('#result'),token=document.querySelector('#token');
 const raw=document.querySelector('#number').value;
 if(!/^[a-f0-9]{64}$/.test(token.value)||!/^(0|[1-9][0-9]{0,6})$/.test(raw)){result.textContent='Masukkan token dan angka valid';return}
 try{
  const r=await fetch('/api/double/'+raw,{headers:{Authorization:'Bearer '+token.value},cache:'no-store'});
  result.textContent=r.ok?String(await r.json()):'API HTTP '+r.status;
 }catch{result.textContent='API tidak tersedia'}
 finally{token.value=''}
});
