#!/usr/bin/env python3
"""Build the bounded offline playground from the real compiler workspace."""
import argparse,hashlib,os,pathlib,subprocess,sys
ROOT=pathlib.Path(__file__).resolve().parents[1]
p=argparse.ArgumentParser()
p.add_argument("--out",type=pathlib.Path,default=ROOT/"dist/ternscript-playground.html")
a=p.parse_args()
env={k:v for k,v in os.environ.items() if k not in ("RUSTFLAGS","CARGO_ENCODED_RUSTFLAGS","CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS")}
env["CARGO_TARGET_DIR"]=str(ROOT/"target")
env["CARGO_PROFILE_RELEASE_OPT_LEVEL"]="s"
env["CARGO_PROFILE_RELEASE_PANIC"]="abort"
env["CARGO_PROFILE_RELEASE_CODEGEN_UNITS"]="1"
env["CARGO_PROFILE_RELEASE_LTO"]="true"
env["CARGO_PROFILE_RELEASE_STRIP"]="true"
env["CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS"]="-C link-arg=--max-memory=33554432 -C link-arg=-z -C link-arg=stack-size=2097152"
subprocess.run(["cargo","build","--locked","--offline","--release","--target","wasm32-unknown-unknown","-p","tern-browser"],env=env,cwd=ROOT,check=True)
wasm=ROOT/"target/wasm32-unknown-unknown/release/tern_browser.wasm"
data=wasm.read_bytes()
assert data[:8]==b"\0asm\1\0\0\0"
def leb(i):
 v=0;s=0
 while True:
  b=data[i];i+=1;v|=(b&127)<<s
  if not b&128:return v,i
  s+=7
  assert s<=35
i=8;memory=None
while i<len(data):
 section=data[i];i+=1;n,start=leb(i)
 if section==2:
  count,_=leb(start);assert count==0,"offline executable must have zero imports"
 if section==5:
  count,k=leb(start);flags,k=leb(k);minimum,k=leb(k);maximum,k=leb(k)
  assert count==1 and flags==1 and maximum==512
  memory=(minimum*65536,maximum*65536)
 i=start+n
assert memory,"missing bounded memory section"
a.out.parent.mkdir(parents=True,exist_ok=True)
subprocess.run([sys.executable,str(ROOT/"browser/build_playground.py"),str(wasm),str(a.out)],check=True)
print("Verified memory initial/max",*memory,"Wasm SHA256",hashlib.sha256(data).hexdigest())
