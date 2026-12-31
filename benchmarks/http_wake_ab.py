#!/usr/bin/env python3
"""Repeatable local typed JSON HTTP workload. No production ranking claim."""
import concurrent.futures as cf, http.client, json, os, pathlib, resource, signal, socket, statistics, subprocess, tempfile, threading, time
ROOT=pathlib.Path(__file__).resolve().parent
PROJECT=ROOT.parent
CLI=PROJECT/'target/release/ternscript'
STAGE_LIB=PROJECT/'target/release/libtern_http.a'
assert STAGE_LIB.is_file()
allowed=sorted(os.sched_getaffinity(0))
assert len(allowed)>=3
workers=min(4,len(allowed)-1)
server_cores=allowed[:workers];client_cores=allowed[workers:]
# Same CPU set for both server processes. Client is pinned to disjoint set.
os.sched_setaffinity(0,set(client_cores))
def cmd(a,env=None):
 return subprocess.check_output([str(x) for x in a],env=env,stderr=subprocess.STDOUT,text=True).strip()
buildenv={**os.environ,'TERN_HTTP_LIB':str(STAGE_LIB)}
clients=16;per=128;warm=64;total=clients*per+warm
with tempfile.TemporaryDirectory(prefix='tern-wake-ab-') as d:
 d=pathlib.Path(d);ternexe=d/'tern-http'
 with socket.socket() as s:s.bind(('127.0.0.1',0));port=s.getsockname()[1]
 source=d/'main.tern'
 source.write_text((PROJECT/'examples/benchmark_server/main.tern').read_text().replace('8112,4096',f'{port},{total}'))
 (d/'ternscript.toml').write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{port}"]\n')
 cmd([CLI,'build',source,'--profile','release','-o',ternexe],buildenv)
 sizes={'tern-http':ternexe.stat().st_size}
 def req(i):
  con=http.client.HTTPConnection('127.0.0.1',port,timeout=5)
  t=time.perf_counter_ns()
  try:
   con.request('GET',f'/bench/{i}',headers={'Connection':'close'})
   r=con.getresponse();data=r.read()
   assert r.status==200 and json.loads(data)=={'id':i,'checksum':i%97},(i,r.status,data)
   return (time.perf_counter_ns()-t)/1e6
  finally:con.close()
 def run(label,round_no,wcount):
  prog,argv=ternexe,[]
  env={**{k:v for k,v in os.environ.items() if not k.startswith('TERN_')},'GOMAXPROCS':str(workers),'TERN_ALLOW_LISTEN':f'127.0.0.1:{port}','TERN_HTTP_WORKERS':str(wcount)}
  if label=='wake':env['TERN_HTTP_WAKE_POLL']='1'
  log=d/f'{label}-{round_no}.log'
  before=resource.getrusage(resource.RUSAGE_CHILDREN)
  peak=[0];stop=threading.Event()
  with log.open('w+') as err:
   proc=subprocess.Popen(['taskset','-c',','.join(map(str,server_cores)),str(prog),*argv],env=env,stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=err)
   def sample():
    while not stop.is_set():
     try:
      for line in pathlib.Path(f'/proc/{proc.pid}/status').read_text().splitlines():
       if line.startswith('VmHWM:'):peak[0]=max(peak[0],int(line.split()[1]))
     except (OSError,ValueError):pass
     stop.wait(.01)
   thread=threading.Thread(target=sample,daemon=True);thread.start()
   try:
    deadline=time.monotonic()+10
    while 'listening' not in log.read_text():
     assert proc.poll() is None and time.monotonic()<deadline,log.read_text()
     time.sleep(.01)
    for i in range(warm):req(i)
    def batch(worker):
     return [req(warm+worker*per+j) for j in range(per)]
    t=time.perf_counter()
    with cf.ThreadPoolExecutor(max_workers=clients) as pool:lats=sorted(x for rows in pool.map(batch,range(clients)) for x in rows)
    elapsed=time.perf_counter()-t
    
    output,_=proc.communicate(timeout=10)
    assert proc.returncode==0 and output==b'0\n',(proc.returncode,log.read_text(),output)
    after=resource.getrusage(resource.RUSAGE_CHILDREN)
    def percentile(p):return round(lats[int((len(lats)-1)*p)],3)
    return {'language':label,'round':round_no,'workers':wcount,'requests':len(lats),'errors':0,'rps':round(len(lats)/elapsed,2),'p50_ms':percentile(.5),'p95_ms':percentile(.95),'p99_ms':percentile(.99),'observed_peak_rss_kib':peak[0],'server_cpu_s_including_warmup_start_shutdown':round(after.ru_utime+after.ru_stime-before.ru_utime-before.ru_stime,4)}
   finally:
    stop.set();thread.join()
    if proc.poll() is None:proc.kill();proc.wait()
 runs=[]
 for wcount in (1,4,8):
  for i in range(3):
   for label in (('old','wake') if i%2==0 else ('wake','old')):
    result=run(label,i+1,wcount);runs.append(result);print(result,flush=True)
 report={'scope':'identical integrated candidate binary, opt-in readiness vs old transport; same local CPU affinity and workload, 3 alternating rounds per thread count; exact response, no TLS/DB, not production benchmark','version':cmd([CLI,'--version']),'server_cores':server_cores,'client_cores':client_cores,'clients':clients,'requests_per_client':per,'warmup_per_run':warm,'binary_sizes':sizes,'runs':runs,'medians':{str(w):{label:{k:statistics.median(x[k] for x in runs if x['language']==label and x['workers']==w) for k in ('rps','p95_ms','observed_peak_rss_kib','server_cpu_s_including_warmup_start_shutdown')} for label in ('old','wake')} for w in (1,4,8)}}
 (pathlib.Path(os.environ.get('TERN_WAKE_REPORT',str(PROJECT/'docs/http-wake-ab-results.json')))).write_text(json.dumps(report,indent=2)+'\n')
 print(json.dumps(report,indent=2))
