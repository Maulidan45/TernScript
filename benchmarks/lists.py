#!/usr/bin/env python3
"""Small native dynamic collection microbenchmark, not an end-to-end service."""
import pathlib,tempfile,subprocess,time,statistics,json,resource
root=pathlib.Path(__file__).resolve().parents[1];cli=root/"target/release/ternscript"
with tempfile.TemporaryDirectory() as d:
 p=pathlib.Path(d);f=p/"main.tern";exe=p/"list"
 f.write_text('''use std.collections
var values=collections.list()
for i in 0..100000 {collections.push(values,i)}
var total=0
for i in 0..100000 {total+=collections.get(values,i)}
assert(collections.len(values)==100000)
assert(total==4999950000)
collections.clear(values)
assert(collections.len(values)==0)
''')
 subprocess.run([cli,"build",f,"--profile","size","-o",exe],check=True,capture_output=True)
 # Linux wait4 gives per-child peak RSS separately from Python/compiler.
 def run():
  t=time.perf_counter()
  import os
  pid=os.posix_spawn(str(exe),[str(exe)],os.environ)
  _,status,usage=os.wait4(pid,0)
  assert status==0,status
  return (time.perf_counter()-t)*1000,usage.ru_maxrss
 for _ in range(3):run()
 samples=[run() for _ in range(30)]
 print(json.dumps({"scope":"native Linux x86-64 size profile; 100000 pushes and indexed reads, checked sum, clear; includes process startup; 30 warm launches","executable_bytes":exe.stat().st_size,"samples":len(samples),"median_ms":round(statistics.median(x[0] for x in samples),3),"p95_ms":round(sorted(x[0] for x in samples)[28],3),"peak_child_rss_kib":max(x[1] for x in samples)},indent=2))
