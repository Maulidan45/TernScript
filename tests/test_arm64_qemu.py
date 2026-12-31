#!/usr/bin/env python3
"""Actual ARM64 Linux instruction execution under QEMU, not real ARM hardware."""
import hashlib,json,os,pathlib,struct,subprocess,tempfile
root=pathlib.Path(__file__).resolve().parents[1]
tools=root.parent/".tern-arm64-toolchain"
qemu=tools/"cross-root/usr/bin/qemu-aarch64";sysroot=tools/"arm-root"
cli=root/"target/aarch64-unknown-linux-gnu/release/ternscript"
env={**os.environ,"PATH":"/tmp/tern-arm64-probe/bin:"+os.environ["PATH"]}
def call(command,expect=0,timeout=120):
 r=subprocess.run([str(x) for x in command],capture_output=True,text=True,env=env,timeout=timeout)
 assert r.returncode==expect,(command,r.returncode,r.stdout[-1000:],r.stderr[-1000:])
 return r.stdout
def arm(*args,expect=0):
 return call([qemu,"-L",sysroot,cli,*args],expect=expect)
data=cli.read_bytes();assert data[:4]==b"\x7fELF" and data[4]==2 and struct.unpack_from("<H",data,18)[0]==183
report={"scope":"ARM64 Linux developer CLI startup, checks and ARM64 native code execution under QEMU user emulation; not native ARM hardware","cli_bytes":len(data),"sha256":hashlib.sha256(data).hexdigest(),"version":arm("--version").strip(),"cases":[]}
cases=[
 ("examples/hello.tern","Hello, World!\n"),
 ("examples/calculator.tern","Answer: 30\n120\n"),
 ("examples/control.tern","Hello, Dana\n3\n10\n"),
 ("examples/module_project/main.tern","12\n10\n5\n2\n"),
 ("tests/fixtures/imported_records/main.tern","42\n"),
 ("tests/language/arithmetic.tern",""),
 ("tests/language/nested.tern","42\n99\n3\n8\n"),
 ("tests/language/ownership.tern",""),
 ("tests/language/variants.tern",""),
]
with tempfile.TemporaryDirectory(prefix="tern-arm64-test.") as d:
 d=pathlib.Path(d)
 for i,(source,expected) in enumerate(cases):
  src=root/source;exe=d/f"app{i}"
  assert arm("check",src).strip()=="Check passed"
  arm("build",src,"--profile","size","-o",exe)
  data=exe.read_bytes()
  assert data[:4]==b"\x7fELF" and data[4]==2 and struct.unpack_from("<H",data,18)[0]==183
  actual=call([qemu,"-L",sysroot,exe]);assert actual==expected,(source,actual,expected)
  report["cases"].append({"source":source,"bytes":len(data),"sha256":hashlib.sha256(data).hexdigest(),"exact_stdout":True})
  print(source,len(data),"AArch64 ELF under QEMU passed",flush=True)
 bad=d/"bad.tern";bad.write_text("print(unknown_variable)")
 arm("check",bad,expect=1)
 env["TERN_WASM_LD"]=str(root.parent/".tern-lld/root/usr/lib/llvm-19/bin/wasm-ld")
 wasm=d/"hello.wasm";arm("build",root/"examples/hello.tern","--target","wasm","--profile","size","-o",wasm)
 assert wasm.read_bytes()[:4]==b"\0asm"
 actual=call(["node",root/"targets/wasm/run.mjs",wasm]);assert "Hello, World!" in actual,actual
 report["wasm_bytes"]=wasm.stat().st_size
 print("Wasm emitted by emulated ARM64 compiler, real Node Wasm output verified",wasm.stat().st_size,"B")
(root/"docs/arm64-qemu-alpha79-gate6.json").write_text(json.dumps(report,indent=2)+"\n")
