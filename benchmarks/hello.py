#!/usr/bin/env python3
"""Warm local process launch benchmark; includes OS spawn/wait overhead."""
import json, os, pathlib, platform, statistics, subprocess, tempfile, time
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=ROOT/"target/release/ternscript"
def measure(exe):
    data=[];rss=[]
    devnull=os.open(os.devnull,os.O_WRONLY)
    try:
        for i in range(110):
            t=time.perf_counter_ns()
            pid=os.posix_spawn(str(exe),[str(exe)],os.environ,file_actions=[(os.POSIX_SPAWN_DUP2,devnull,1),(os.POSIX_SPAWN_DUP2,devnull,2)])
            _,status,usage=os.wait4(pid,0)
            assert status==0
            if i>=10:
                data.append((time.perf_counter_ns()-t)/1e6);rss.append(usage.ru_maxrss)
    finally:os.close(devnull)
    data.sort()
    return {"bytes":exe.stat().st_size,"samples":len(data),"p50_ms":round(statistics.median(data),3),"p95_ms":round(data[94],3),"p99_ms":round(data[98],3),"peak_child_rss_kib":max(rss)}
with tempfile.TemporaryDirectory() as d:
    d=pathlib.Path(d);t=d/"tern";c=d/"c";source=d/"hello.c"
    subprocess.run([CLI,"build",ROOT/"examples/hello.tern","--profile","size","-o",t],check=True,stdout=subprocess.DEVNULL)
    source.write_text('#include <stdio.h>\nint main(void){puts("Hello, World!");return 0;}\n')
    subprocess.run(["cc","-Os","-s","-pie","-Wl,--gc-sections","-Wl,-z,relro,-z,now",source,"-o",c],check=True)
    assert subprocess.check_output([t])==subprocess.check_output([c])==b"Hello, World!\n"
    w=d/"hello.wasm"
    subprocess.run([CLI,"build",ROOT/"examples/hello.tern","--profile","size","--target","wasm","-o",w],check=True,stdout=subprocess.DEVNULL)
    out={"host":platform.platform(),"cpu_count":os.cpu_count(),"scope":"local warm launches, dynamically linked Linux x86-64, 10 warmups, 100 samples; no HTTP performance measured","tern_native":measure(t),"c_native":measure(c),"tern_wasm_bytes":w.stat().st_size}
    print(json.dumps(out,indent=2))
