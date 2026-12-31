// TernScript deployment gateway: fixed loopback child, exact route whitelist,
// bounded HTTP and static assets. Does not implement public user sessions.
import http from 'node:http';
import {spawn} from 'node:child_process';
import {timingSafeEqual} from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
const root=path.dirname(fileURLToPath(import.meta.url));
const cfg=JSON.parse(fs.readFileSync(path.join(root,'deployment.json'),'utf8'));
let tmp;
const fail=()=>{if(tmp){try{fs.rmSync(tmp,{recursive:true,force:true})}catch{}};console.error('TernScript: invalid deployment configuration');process.exit(78)};
const portText=process.env.PORT??(cfg.target==='vercel'?'80':'8080');
const port=Number(portText);
if (!/^[1-9][0-9]{0,4}$/.test(portText)||port<1||port>65535||port===cfg.port) fail();
const bind=process.env.TERN_DEPLOY_BIND??'127.0.0.1';
if (!['127.0.0.1','0.0.0.0'].includes(bind)) fail();
if (bind==='0.0.0.0'&&process.env.TERN_DEPLOY_TLS_TERMINATED!=='1') fail();
const token=process.env.TERN_DEPLOY_BEARER;
if (!token||!/^[a-f0-9]{64}$/.test(token)) fail();
const expectedAuth=Buffer.from('Bearer '+token,'ascii');
tmp=fs.mkdtempSync(path.join(os.tmpdir(),'tern-deploy-'));
fs.chmodSync(tmp,0o700);
const secret=(name,value)=>{const p=path.join(tmp,name);fs.writeFileSync(p,value,{mode:0o600,flag:'wx'});return p};
const childEnv={PATH:'/usr/bin:/bin',LANG:'C.UTF-8',TERN_ALLOW_LISTEN:'127.0.0.1:'+cfg.port,TERN_HTTP_BEARER_FILE:secret('bearer',token),TERN_HTTP_GRACEFUL:'1',TERN_HTTP_WORKERS:'4',TERN_HTTP_HANDLER_FUEL:'20000'};
// Extended native lifetimes remain explicitly operator opt-in. The
// compiled route still sets the finite connection budget.
if(process.env.TERN_DEPLOY_LONG_RUN!==undefined){
 if(process.env.TERN_DEPLOY_LONG_RUN!=='1')fail();
 childEnv.TERN_HTTP_LONG_RUN='1';
}
if(cfg.store){
 if(cfg.target==='vercel')fail();
 const dir=process.env.TERN_DEPLOY_STORE_DIR;
 if(!dir||!path.isAbsolute(dir))fail();
 try{const s=fs.lstatSync(dir);if(!s.isDirectory()||s.isSymbolicLink()||fs.realpathSync(dir)!==dir||(s.mode&0o7777)!==0o700||s.uid!==process.getuid())fail();}catch{fail()}
 childEnv.TERN_ALLOW_DB_STORE=cfg.store;childEnv.TERN_DB_STORE_DIR=dir;
}
if(cfg.firestore){
 const value=process.env.TERN_DEPLOY_FIRESTORE_TOKEN;
 if(!value||value.length>8192||!/^[!-~]+$/.test(value))fail();
 childEnv.TERN_FIRESTORE_CLOUD='1';
 childEnv.TERN_ALLOW_FIRESTORE_CLOUD=cfg.firestore.project;
 childEnv.TERN_FIRESTORE_CLOUD_AUTH=cfg.firestore.auth;
 childEnv.TERN_FIRESTORE_TOKEN_FILE=secret('firestore',value);
 if(cfg.firestore.write)childEnv.TERN_ALLOW_FIRESTORE_CLOUD_WRITE=cfg.firestore.project;
 if(cfg.firestore.delete)childEnv.TERN_ALLOW_FIRESTORE_CLOUD_DELETE=cfg.firestore.project;
}
const child=spawn(path.join(root,'app-native'),[],{env:childEnv,stdio:['ignore','ignore','inherit']});
let stopping=false,ready=false,server;
const cleanup=()=>{try{fs.rmSync(tmp,{recursive:true,force:true})}catch{}};
function stop(code){
 if(stopping)return;stopping=true;
 if(server)server.close();
 child.kill('SIGTERM');
 setTimeout(()=>{child.kill('SIGKILL');cleanup();process.exit(code)},4000).unref();
 child.once('exit',()=>{cleanup();process.exit(code)});
}
child.once('error',()=>{cleanup();process.exit(1)});
child.once('exit',()=>{if(!stopping){cleanup();process.exit(1)}});
process.once('SIGTERM',()=>stop(0));process.once('SIGINT',()=>stop(0));
const headers={'Cache-Control':'no-store','X-Content-Type-Options':'nosniff','X-Frame-Options':'DENY','Referrer-Policy':'no-referrer','Content-Security-Policy':"default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'"};
function reply(res,status,body,media='text/plain; charset=utf-8',close=false){
 if(close)res.shouldKeepAlive=false;
 res.writeHead(status,{...headers,'Content-Type':media,'Content-Length':Buffer.byteLength(body),...(close?{Connection:'close'}:{})});res.end(body);
}
const reject=(res,status,body)=>reply(res,status,body,undefined,true);
const mime={'/':'text/html; charset=utf-8','/index.html':'text/html; charset=utf-8','/style.css':'text/css; charset=utf-8','/app.mjs':'text/javascript; charset=utf-8','/tern-host.mjs':'text/javascript; charset=utf-8','/app.wasm':'application/wasm','/contracts.json':'application/json'};
const assets=new Map();
for(const [url,media] of Object.entries(mime)){
 const p=path.join(root,'public',url==='/'?'index.html':url.slice(1));
 if(fs.existsSync(p))assets.set(url,[fs.readFileSync(p),media]);
}
let inFlight=0;
const maxBody=65536;
const bodyDeadlineMs=3000;
const upstreamDeadlineMs=5000;
function upstream(method,target,body,authorization,cb){
 let settled=false,timer;
 const finish=(err,r,b)=>{if(settled)return;settled=true;clearTimeout(timer);cb(err,r,b)};
 const req=http.request({host:'127.0.0.1',port:cfg.port,method,path:target,agent:false,headers:{Host:'127.0.0.1:'+cfg.port,Authorization:authorization,Connection:'close',...(method==='POST'?{'Content-Type':'application/json','Content-Length':body.length}:{})}},res=>{
  let size=0;const chunks=[];
  res.on('data',chunk=>{if(settled)return;size+=chunk.length;if(size>maxBody){finish(new Error('oversized response'));res.destroy()}else chunks.push(chunk)});
  res.on('end',()=>finish(null,res,Buffer.concat(chunks)));
  res.on('aborted',()=>finish(new Error('aborted response')));
  res.on('error',err=>finish(err));
 });
 const cancel=()=>{finish(new Error('cancelled upstream'));req.destroy()};
 timer=setTimeout(()=>{finish(new Error('upstream deadline'));req.destroy()},upstreamDeadlineMs);
 req.on('error',err=>finish(err));req.end(body);
 return cancel;
}
function request(req,res){
 const method=req.method,target=req.url;
 if(!ready){reject(res,503,'Not ready');return;}
 if(!target||target.length>512||target.includes('?')||target.includes('#')){reject(res,400,'Invalid path');return;}
 const bodyOnGet=method==='GET'&&(req.headers['transfer-encoding']!==undefined||Number(req.headers['content-length']||0)!==0);
 if(method==='GET'&&(target==='/healthz'||assets.has(target))){
  if(bodyOnGet){reject(res,400,'Invalid framing');return;}
  if(target==='/healthz'){reply(res,200,'OK');return;}
  const [body,media]=assets.get(target);reply(res,200,body,media);return;
 }
 const matched=cfg.routes.some(r=>r.method===method&&target.startsWith('/api'+r.prefix+'/')&&/^(0|[1-9][0-9]{0,18})$/.test(target.slice(('/api'+r.prefix+'/').length)));
 if(!matched){reject(res,404,'Not found');return;}
 const id=target.slice(target.lastIndexOf('/')+1);if(BigInt(id)>9223372036854775807n){reject(res,400,'Invalid id');return;}
 if(req.rawHeaders.filter((_,i)=>i%2===0&&req.rawHeaders[i].toLowerCase()==='authorization').length!==1){reject(res,401,'Unauthorized');return;}
 const auth=req.headers.authorization;
 // Reject wrong credentials before body consumption, a gateway slot or the
 // child's finite native connection budget. The child independently checks auth.
 if(typeof auth!=='string'||!/^Bearer [a-f0-9]{64}$/.test(auth)||!timingSafeEqual(Buffer.from(auth,'ascii'),expectedAuth)){reject(res,401,'Unauthorized');return;}
 if(inFlight>=32){reject(res,503,'Busy');return;}
 if(req.headers['transfer-encoding']||bodyOnGet){reject(res,400,'Invalid framing');return;}
 const length=Number(req.headers['content-length']||0);
 if(!Number.isSafeInteger(length)||length<0||length>maxBody){reject(res,413,'Too large');return;}
 if(method==='POST'&&req.headers['content-type']!=='application/json'){reject(res,415,'JSON required');return;}
 inFlight++;let finished=false,cancelUpstream;
 const done=(status,body,media,close=false)=>{
  if(finished)return;finished=true;clearTimeout(bodyTimer);inFlight--;
  if(!res.destroyed)reply(res,status,body,media,close);
 };
 // A hard elapsed-time deadline is independent of periodic Node timeout scans
 // and cannot be extended by small partial-body arrivals.
 const bodyTimer=setTimeout(()=>done(408,'Request timeout',undefined,true),bodyDeadlineMs);
 res.once('close',()=>{if(finished)return;finished=true;clearTimeout(bodyTimer);inFlight--;if(cancelUpstream)cancelUpstream()});
 let size=0;const parts=[];
 req.on('data',b=>{if(finished)return;size+=b.length;if(size>maxBody){done(413,'Too large',undefined,true)}else parts.push(b)});
 req.on('error',()=>done(400,'Bad request',undefined,true));
 req.on('aborted',()=>done(400,'Bad request',undefined,true));
 req.on('end',()=>{if(finished)return;clearTimeout(bodyTimer);if(size!==length){done(400,'Invalid length',undefined,true);return;}
  cancelUpstream=upstream(method,target.slice(4),Buffer.concat(parts),auth,(err,r,b)=>{
   if(err){done(502,'Backend unavailable');return;}
   const mt=r.headers['content-type'];const allowed=typeof mt==='string'&&['application/json','application/json; charset=utf-8','text/plain; charset=utf-8'].includes(mt);
   if(!allowed||r.statusCode<200||r.statusCode>599){done(502,'Invalid backend response');return;}
   done(r.statusCode,b,mt);
  });
 });
}
server=http.createServer({requestTimeout:10000,headersTimeout:5000,connectionsCheckingInterval:1000,maxHeaderSize:8192},request);
server.maxConnections=64;server.keepAliveTimeout=1000;
server.on('error',()=>stop(1));
server.listen(port,bind,()=>{
 let attempts=0;
 const check=()=>upstream('GET','/health',Buffer.alloc(0),'Bearer '+token,(err,resp)=>{
  if(stopping||ready)return;
  if(!err&&resp.statusCode===200){ready=true;console.log('TernScript deployment ready on port '+port)}
  else if(++attempts<40)setTimeout(check,250);else stop(1);
 });
 check();
});
