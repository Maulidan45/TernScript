#!/usr/bin/env python3
"""Repeatable local typed JSON HTTP workload. No production ranking claim."""
import concurrent.futures as cf, http.client, json, os, pathlib, resource, signal, socket, statistics, subprocess, tempfile, threading, time
ROOT=pathlib.Path(__file__).resolve().parent
PROJECT=ROOT.parents[1]
CLI=PROJECT/'target/release/ternscript'
GO=pathlib.Path(os.environ.get('GO_BIN',str(PROJECT.parent/'.tern-go127/go/bin/go'))).resolve()
assert GO.is_file()
allowed=sorted(os.sched_getaffinity(0))
assert len(allowed)>=3
workers=min(4,len(allowed)-1)
server_cores=allowed[:workers];client_cores=allowed[workers:]
# Same CPU set for both server processes. Client is pinned to disjoint set.
os.sched_setaffinity(0,set(client_cores))
def cmd(a,env=None):
 return subprocess.check_output([str(x) for x in a],env=env,stderr=subprocess.STDOUT,text=True).strip()
goenv={**os.environ,'GOTOOLCHAIN':'local','GOPROXY':'off','GOSUMDB':'off','CGO_ENABLED':'0','GOCACHE':str(PROJECT.parent/'ternscript-go-baseline/gocache'),'GOPATH':str(PROJECT.parent/'ternscript-go-baseline/gopath')}
clients=16;per=128;warm=64;total=clients*per+warm
with tempfile.TemporaryDirectory(prefix='tern-go-run-') as d:
 d=pathlib.Path(d);gohello=d/'go-hello';goexe=d/'go-http';ternhello=d/'tern-hello';ternexe=d/'tern-http'
 cmd([GO,'build','-trimpath','-ldflags=-s -w','-o',gohello,ROOT/'hello.go'],goenv)
 cmd([GO,'build','-trimpath','-ldflags=-s -w','-o',goexe,ROOT/'server.go'],goenv)
 cmd([CLI,'build',PROJECT/'examples/hello.tern','--profile','size','-o',ternhello])
 expected=b'Hello, World!\n'
 for prog in [gohello,ternhello]:assert subprocess.check_output([prog])==expected
 with socket.socket() as s:s.bind(('127.0.0.1',0));port=s.getsockname()[1]
 source=d/'main.tern'
 source.write_text((PROJECT/'examples/benchmark_server/main.tern').read_text().replace('8112,4096',f'{port},{total}'))
 (d/'ternscript.toml').write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{port}"]\n')
 cmd([CLI,'build',source,'--profile','release','-o',ternexe])
 sizes={p.name:{'bytes':p.stat().st_size,'dynamic': 'statically linked' not in cmd(['file',p]) and 'dynamically linked' in cmd(['file',p])} for p in (gohello,ternhello,goexe,ternexe)}
 def req(i):
  con=http.client.HTTPConnection('127.0.0.1',port,timeout=5)
  t=time.perf_counter_ns()
  try:
   con.request('GET',f'/bench/{i}',headers={'Connection':'close'})
   r=con.getresponse();data=r.read()
   assert r.status==200 and json.loads(data)=={'id':i,'checksum':i%97},(i,r.status,data)
   return (time.perf_counter_ns()-t)/1e6
  finally:con.close()
 def run(label,round_no):
  prog,argv=(goexe,[str(port)]) if label=='Go' else (ternexe,[])
  env={**{k:v for k,v in os.environ.items() if not k.startswith('TERN_')},'GOMAXPROCS':str(workers),'TERN_ALLOW_LISTEN':f'127.0.0.1:{port}','TERN_HTTP_WORKERS':str(workers)}
  if label=='TernScript' and os.environ.get('TERN_COMPARE_WAKE')=='1':env['TERN_HTTP_WAKE_POLL']='1'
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
    if label=='Go':proc.send_signal(signal.SIGTERM)
    output,_=proc.communicate(timeout=10)
    assert proc.returncode==0 and (label=='Go' or output==b'0\n'),(proc.returncode,log.read_text(),output)
    after=resource.getrusage(resource.RUSAGE_CHILDREN)
    def percentile(p):return round(lats[int((len(lats)-1)*p)],3)
    return {'language':label,'round':round_no,'requests':len(lats),'errors':0,'rps':round(len(lats)/elapsed,2),'p50_ms':percentile(.5),'p95_ms':percentile(.95),'p99_ms':percentile(.99),'observed_peak_rss_kib':peak[0],'server_cpu_s_including_warmup_start_shutdown':round(after.ru_utime+after.ru_stime-before.ru_utime-before.ru_stime,4)}
   finally:
    stop.set();thread.join()
    if proc.poll() is None:proc.kill();proc.wait()
 runs=[]
 for i in range(3):
  for label in (('TernScript','Go') if i%2==0 else ('Go','TernScript')):
   result=run(label,i+1);runs.append(result);print(result,flush=True)
 report={'scope':'same-host loopback HTTP/1.1 JSON GET, connection close, no TLS/DB, exact client response validation; 3 alternating rounds, not production superiority; Go CGO disabled stripped, Tern release profile for API throughput, size profile for Hello, dynamically linked to OS libc, Tern bounded worker pool vs Go standard net/http; not identical implementations or security policy','tern_wake_opt_in':os.environ.get('TERN_COMPARE_WAKE')=='1','version':{'go':cmd([GO,'version']),'ternscript':cmd([CLI,'--version'])},'server_cores':server_cores,'client_cores':client_cores,'workers':workers,'clients':clients,'requests_per_client':per,'warmup_per_run':warm,'binary_sizes':sizes,'runs':runs,'median_rps':{label:statistics.median(x['rps'] for x in runs if x['language']==label) for label in ('TernScript','Go')}}
 (pathlib.Path(os.environ.get('TERN_GO_REPORT',str(PROJECT/'docs/go-comparison-results.json')))).write_text(json.dumps(report,indent=2)+'\n')
 print(json.dumps(report,indent=2))
