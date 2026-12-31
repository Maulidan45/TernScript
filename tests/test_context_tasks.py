#!/usr/bin/env python3
"""Native LLVM contextual task groups with exact copied Int64 and bounded frames."""
import os,pathlib,subprocess,tempfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
N=0
def check(ok,why=None):
 global N
 assert ok,why
 N+=1
def cmd(args,ok=True):
 r=subprocess.run(list(map(str,args)),capture_output=True,text=True,timeout=35)
 if ok: assert r.returncode==0,(r.args,r.stdout,r.stderr)
 return r
with tempfile.TemporaryDirectory() as td:
 p=pathlib.Path(td)
 source=p/"main.tern"
 perms=p/"ternscript.toml"
 perms.write_text("[permissions]\ntask_schedule=true\n")
 def write(s):
  source.write_text("use std.task\n"+s)
 def run(s,profile,want,err=None):
  write(s)
  exe=p/"app"
  cmd([CLI,"build",source,"--profile",profile,"-o",exe])
  r=cmd([exe])
  check(r.stdout==want,(s,r.stdout,want,r.stderr))
  check(err in r.stderr if err else not r.stderr,(s,r.stderr))
 def bad(s,err,target="native"):
  write(s)
  args=[CLI,"check",source,"--format","json"]
  if target=="wasm": args+=["--target","wasm"]
  r=cmd(args,False)
  check(r.returncode!=0 and err in r.stdout+r.stderr,(s,r))
 a='async fn worker(n:Int){let saved=n\nawait task.sleep(0)\nassert(saved==n)\nprint(n)}\n'
 for profile in ("debug","release","size"):
  run(a+'print(task.run_int(worker,-9223372036854775807-1,worker,9223372036854775807,worker,0))',profile,"-9223372036854775808\n9223372036854775807\n0\n0\n")
  run('async fn w(n:Int){let a=[n,2]\nawait task.sleep(0)\nprint(a[0]+a[1])}\nprint(task.run_int(w,40))',profile,'42\n0\n')
  run('fn mark(n:Int)->Int{print(n)\nreturn n}\n'+a+'print(task.run_for_int(mark(1000),worker,mark(4),worker,mark(9)))',profile,"1000\n4\n9\n4\n9\n0\n")
  run('async fn sender(n:Int){await task.sleep(3)\nawait task.send(0,n)}\nasync fn receiver(n:Int){let got=await task.recv(0)\nassert(got==n)\nprint(got)}\nprint(task.run_int(receiver,-9,sender,-9))',profile,"-9\n0\n")
  run('async fn worker(n:Int){print(n)\nawait task.sleep(100)\nprint(999)}\nprint(task.run_for_int(10,worker,4))\nprint(task.run_int(worker,8))',profile,"4\n75\n8\n999\n0\n","TERN-R0403")
  run('async fn worker(n:Int){let v=await task.recv(n)\nprint(v)}\nprint(task.run_int(worker,1))',profile,"76\n","TERN-R0407")
  run(a+'print(task.run_for_int(0,worker,1))',profile,"64\n","TERN-R0401")
  run(a+'print(task.run_int('+','.join(f'worker,{i}' for i in range(64))+'))',profile,''.join(f'{i}\n' for i in range(64))+"0\n")
  run(a+'for i in 0..100 {assert(task.run_int(worker,i)==0)}',profile,''.join(f'{i}\n' for i in range(100)))
  run(a+'async fn other(){print(42)}\nprint(task.run(other))\nprint(task.run_int(worker,7))',profile,"42\n0\n7\n0\n")
  locals_src='async fn worker(n:Int){\n'+'\n'.join(f'let a{i}=n' for i in range(256))+'\nawait task.sleep(0)\nassert(a255==n)\nprint(a0)\n}\n'
  run(locals_src+'print(task.run_int(worker,123))',profile,"123\n0\n")
 for name,value in (("one",7),("two",9)):
  (p/(name+".tern")).write_text(f"use std.task\nasync fn worker(n:Int){{await task.sleep(0)\nprint(n+{value})}}\npub fn go(n:Int)->Int=task.run_int(worker,n)\n")
 run("use one\nuse two\nprint(one.go(1))\nprint(two.go(1))","size","8\n0\n10\n0\n")
 for s,e in [
  (a+'print(task.run(worker))',"TERN-E0220"),
  ('async fn worker(){}\nprint(task.run_int(worker,1))',"TERN-E0220"),
  (a+'print(task.run_int(worker,true))',"TERN-E0201"),
  (a+'print(task.run_for_int(false,worker,1))',"TERN-E0201"),
  (a+'print(task.run_int(worker))',"TERN-E0220"),
  (a+'print(task.run_int())',"TERN-E0220"),
  (a+'print(task.run_for_int(1000))',"TERN-E0220"),
  (a+'print(task.run_int('+','.join(f'worker,{i}' for i in range(65))+'))',"TERN-E0220"),
  (a+'worker(1)',"TERN-E0220"),
  ('async fn w(n){}',"TERN-E0220"),
  ('async fn w(n:Float){}',"TERN-E0220"),
  ('async fn w(n:Int,m:Int){}',"TERN-E0220"),
  ('fn w(n:Int){}\nprint(task.run_int(w,1))',"TERN-E0220"),
  ('fn spin(n:Int)->Int{var i=0\nwhile i<n{i+=1}\nreturn i}\nasync fn w(n:Int){print(spin(n))}',"TERN-E0220"),
  ('fn recur(n:Int)->Int=recur(n)\nasync fn w(n:Int){print(recur(n))}',"TERN-E0220"),
  ('use std.db\nfn q(n:Int)->Int=db.query("SELECT 1")\nasync fn w(n:Int){print(q(n))}',"TERN-E0220"),
  ('async fn w(n:Int){}\nfn f(n:Int)->Int=task.run_int(w,n)\nasync fn v(n:Int){print(f(n))}',"TERN-E0220"),
  ('async fn w(n:Int){if true{for x in [n,2]{await task.sleep(x)}}}',"TERN-E0220"),
  (locals_src.replace("await task.sleep(0)","let excess=n\nawait task.sleep(0)")+'print(task.run_int(worker,1))',"TERN-E0220"),
 ]: bad(s,e)
 bad(a+'print(task.run_int(worker,1))',"TERN-E0402","wasm")
 perms.write_text("[permissions]\n")
 bad(a+'print(task.run_int(worker,1))',"TERN-E0403")
print(f"{N} contextual task behavior, exactness, deadline, bounds, module, permission and compile checks passed.")
