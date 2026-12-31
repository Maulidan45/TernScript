#!/usr/bin/env python3
"""Actual bounded native async integer file I/O; strict grant and cancellation scope."""
import os,pathlib,subprocess,tempfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get('TERN_TEST_CLI',ROOT/'target/release/ternscript')).resolve()
checks=0
with tempfile.TemporaryDirectory(prefix='tern-async-fs-') as d:
 p=pathlib.Path(d).resolve();src=p/'main.tern';exe=p/'app';fd=p/'input';fd.mkdir(mode=0o700);manifest=p/'ternscript.toml';f=fd/'input.txt'
 grant='[permissions]\ntask_schedule=true\nfilesystem_read=["input.txt"]\n';manifest.write_text(grant)
 env={**os.environ,'TERN_ALLOW_FS_READ':'input.txt','TERN_FS_READ_DIR':str(fd)}
 def call(args,ok=True,runenv=env):
  global checks
  r=subprocess.run(list(map(str,args)),capture_output=True,text=True,timeout=45,env=runenv)
  assert (r.returncode==0)==ok,(args,r.returncode,r.stdout,r.stderr);checks+=1;return r
 def write(s):src.write_text('use std.task\nuse std.fs\n'+s)
 def setfile(data):
  if f.is_symlink():f.unlink()
  f.write_bytes(data);f.chmod(0o600)
 def build(s,prof):write(s);call([CLI,'build',src,'--profile',prof,'-o',exe])
 def check(want,runenv=env,err=None):
  r=call([exe],runenv=runenv);assert r.stdout==want,(want,r.stdout,r.stderr);assert err in r.stderr if err else not r.stderr,r.stderr
 def bad(s,why,target='native'):
  write(s);r=call([CLI,'check',src,'--target',target],False);assert why in r.stdout+r.stderr,(s,r.stdout,r.stderr)
 sample='''async fn w(){let data=await fs.read_int_for("input.txt",1000)\nmatch data{Some(n)=>print(n)\nNone=>print("none")}}\nprint(task.run(w))'''
 for prof in ('debug','release','size'):
  build(sample,prof)
  for n in (-9223372036854775808,0,42,9223372036854775807):
   setfile(str(n).encode());check(f'{n}\n0\n')
  for invalid in (b'42\n',b'01',b'\xff',b'9223372036854775808',b'0'*65537):
   setfile(invalid);check('none\n0\n')
  setfile(b'42');f.chmod(0o644);check('none\n0\n');f.chmod(0o600)
  no_grant={k:v for k,v in env.items() if k!='TERN_ALLOW_FS_READ'};check('none\n0\n',no_grant)
  real=fd/'real.txt';real.write_bytes(b'42');real.chmod(0o600);f.unlink();f.symlink_to(real);check('none\n0\n');setfile(b'42')
  build(sample.replace('1000','0'),prof);check('none\n0\n')
  build('''async fn w(){let a=await fs.read_int_for("input.txt",1000)\nmatch a{Some(n)=>assert(n==42)\nNone=>assert(false)}\nawait task.sleep(1000)}\nprint(task.run_for(50,w))''',prof);check('75\n',err='TERN-R0403')
  build('''async fn w(){let a=await fs.read_int_for("input.txt",1000)\nmatch a{Some(n)=>assert(n==42)\nNone=>assert(false)}}\nfor i in 0..20{assert(task.run(w)==0)}\nprint(42)''',prof);check('42\n')
  build('''async fn w(){let a=await fs.read_int_for("input.txt",1000)\nmatch a{Some(n)=>assert(n==42)\nNone=>assert(true)}}\nprint(task.run('''+','.join('w' for _ in range(64))+'))',prof);check('0\n')
 bad('let n=fs.read_int_for("input.txt",1000)','TERN-E0220')
 bad('async fn w(){await fs.read_int_for("input.txt",1000)}','TERN-E0220')
 bad('async fn w(){let n=await fs.read_int_for("../input.txt",1000)}','TERN-E0403')
 bad('async fn w(){let f="input.txt"\nlet n=await fs.read_int_for(f,1000)}','TERN-E0403')
 bad('async fn w(){let n=await fs.read_int_for("input.txt",false)}','TERN-E0201')
 bad('async fn w(){let n:Int=await fs.read_int_for("input.txt",1000)}','TERN-E0201')
 bad('async fn w(){let n=fs.read_text("input.txt")\nawait task.sleep(0)}','TERN-E0220')
 bad('fn get()->Text=fs.read_text("input.txt")\nasync fn w(){let n=get()\nawait task.sleep(0)}','TERN-E0220')
 bad(sample,'TERN-E0402','wasm')
 manifest.write_text('[permissions]\ntask_schedule=true\n');bad(sample,'TERN-E0403')
 manifest.write_text('[permissions]\nfilesystem_read=["input.txt"]\n');bad(sample,'TERN-E0403')
print(f'PASS {checks} native async file integer read operations: real granted file, UTF-8/canonical Int, timeout, worker cap, symlink/mode/grant and denied sync/wasm.')
