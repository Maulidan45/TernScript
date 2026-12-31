#!/usr/bin/env python3
"""Linux host cross-link proof; actual Windows execution separately required."""
import argparse,hashlib,json,os,pathlib,struct,subprocess,tempfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
p=argparse.ArgumentParser(description=__doc__)
p.add_argument("--clang",required=True,type=pathlib.Path)
p.add_argument("--emitter",required=True,type=pathlib.Path)
p.add_argument("--out",required=True,type=pathlib.Path)
a=p.parse_args()
a.out.mkdir(exist_ok=False,parents=True)
def call(cmd):
 r=subprocess.run(list(map(str,cmd)),capture_output=True,text=True,timeout=120)
 assert r.returncode==0,(str(cmd),r.stderr[-2000:])
 return r.stdout
version=call([a.clang,"--version"]).splitlines()[0]
assert "clang version 19.1.7" in version,version
cases=["examples/hello.tern","examples/calculator.tern","examples/control.tern","examples/module_project/main.tern","tests/language/arithmetic.tern","tests/language/nested.tern","tests/language/ownership.tern","tests/language/variants.tern"]
report={"scope":"Windows x64 PE cross-link only; NOT actual Windows runtime execution","clang":version,"examples":[]}
with tempfile.TemporaryDirectory(prefix="tern-win-cross.") as d:
 d=pathlib.Path(d)
 for i,src in enumerate(cases):
  ll=d/f"{i}.ll";obj=d/f"{i}.obj";exe=a.out/(pathlib.Path(src).stem+".exe")
  ir=call([a.emitter,ROOT/src])
  assert "declare i32 @_write(i32, ptr, i32)" in ir and "declare i64 @write" not in ir
  ll.write_text(ir)
  call([a.clang,"-x","ir","-c","-Os","--target=x86_64-w64-windows-gnu",ll,"-o",obj])
  assert struct.unpack_from("<H",obj.read_bytes())[0]==0x8664
  call([a.clang,"--target=x86_64-w64-windows-gnu","-static-libgcc","-Wl,--gc-sections","-Wl,--dynamicbase,--nxcompat,--high-entropy-va",obj,"-o",exe,"-s"])
  data=exe.read_bytes()
  assert data[:2]==b"MZ"
  pe=struct.unpack_from("<I",data,0x3c)[0]
  assert data[pe:pe+4]==b"PE\0\0" and struct.unpack_from("<H",data,pe+4)[0]==0x8664
  assert struct.unpack_from("<H",data,pe+24)[0]==0x20b
  dllchars=struct.unpack_from("<H",data,pe+24+70)[0]
  assert dllchars&0x160==0x160,(src,hex(dllchars))
  imports=call([a.clang.parent/"llvm-objdump","-p",exe])
  dlls=[line.split("DLL Name:",1)[1].strip() for line in imports.splitlines() if "DLL Name:" in line]
  allowed={"msvcrt.dll","kernel32.dll","ntdll.dll","advapi32.dll","userenv.dll","ws2_32.dll","dbghelp.dll","shell32.dll","user32.dll"}
  assert dlls and all(x.lower() in allowed or x.lower().startswith(("api-ms-win-","ext-ms-win-")) for x in dlls),(source if "source" in locals() else src,dlls)
  report["examples"].append({"source":src,"exe":exe.name,"size":len(data),"dll_imports":dlls,"sha256":hashlib.sha256(data).hexdigest(),"ASLR_DEP_high_entropy":True})
  print(src,len(data),"PE32+ x86-64 flags verified",flush=True)
(a.out/"cross-results.json").write_text(json.dumps(report,indent=2)+"\n")
