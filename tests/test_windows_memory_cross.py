#!/usr/bin/env python3
"""Cross-link proof of the Windows memory ABI; not a native OS execution test."""
import argparse,hashlib,json,pathlib,struct,subprocess,tempfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
p=argparse.ArgumentParser(description=__doc__)
p.add_argument("--clang",type=pathlib.Path,required=True)
p.add_argument("--emitter",type=pathlib.Path,required=True)
p.add_argument("--library",type=pathlib.Path,required=True)
p.add_argument("--out",type=pathlib.Path,required=True)
a=p.parse_args()
a.out.mkdir(exist_ok=False,parents=True)
native=["-lkernel32","-ladvapi32","-lntdll","-luserenv","-lws2_32","-ldbghelp"]
def run(args):
 r=subprocess.run(list(map(str,args)),capture_output=True,text=True,timeout=150)
 assert r.returncode==0,(args,r.stderr[-4000:])
 return r.stdout
version=run([a.clang,"--version"]).splitlines()[0]
assert "clang version 19.1.7" in version,version
report={"scope":"Windows native memory runtime PE cross-link proof only; NOT actual Windows execution","clang":version,"library_bytes":a.library.stat().st_size,"library_sha256":hashlib.sha256(a.library.read_bytes()).hexdigest(),"examples":[]}
cases=["examples/text/main.tern","examples/collections_dynamic/main.tern","examples/collections_typed/main.tern","tests/language/text.tern","examples/windows_memory_json/main.tern"]
with tempfile.TemporaryDirectory(prefix="tern-win-memory-cross.") as d:
 d=pathlib.Path(d)
 for i,source in enumerate(cases):
  src=ROOT/source;ll=d/f"{i}.ll";obj=d/f"{i}.o";exe=a.out/(src.parent.name+"-"+src.stem+".exe")
  ir=run([a.emitter,src])
  assert "declare i32 @_write(i32, ptr, i32)" in ir
  ll.write_text(ir)
  run([a.clang,"-x","ir","-c","-Os","--target=x86_64-w64-windows-gnu",ll,"-o",obj])
  assert struct.unpack_from("<H",obj.read_bytes())[0]==0x8664
  run([a.clang,"--target=x86_64-w64-windows-gnu","-static-libgcc","-Wl,--gc-sections","-Wl,--dynamicbase,--nxcompat,--high-entropy-va",obj,a.library,*native,"-o",exe,"-s"])
  data=exe.read_bytes();off=struct.unpack_from("<I",data,0x3c)[0]
  assert data[:2]==b"MZ" and data[off:off+4]==b"PE\0\0" and struct.unpack_from("<H",data,off+4)[0]==0x8664
  assert struct.unpack_from("<H",data,off+24)[0]==0x20b and struct.unpack_from("<H",data,off+24+70)[0]&0x160==0x160
  imports=run([a.clang.parent/"llvm-objdump","-p",exe])
  dlls=[line.split("DLL Name:",1)[1].strip() for line in imports.splitlines() if "DLL Name:" in line]
  allowed={"msvcrt.dll","kernel32.dll","ntdll.dll","advapi32.dll","userenv.dll","ws2_32.dll","dbghelp.dll","shell32.dll","user32.dll"}
  assert dlls and all(x.lower() in allowed or x.lower().startswith(("api-ms-win-","ext-ms-win-")) for x in dlls),(source if "source" in locals() else src,dlls)
  report["examples"].append({"source":source,"exe":exe.name,"bytes":len(data),"dll_imports":dlls,"sha256":hashlib.sha256(data).hexdigest()})
  print(source,len(data),"PE32+ x86-64 flags verified",flush=True)
 denials=["examples/json_parser/main.tern","examples/file_processing/main.tern","examples/cli/main.tern","examples/scoped_users/main.tern","examples/context_tasks/main.tern"]
 for source in denials:
  r=subprocess.run([a.emitter,ROOT/source],capture_output=True,text=True)
  assert r.returncode!=0 and "TERN-E0601" in r.stderr,(source,r.returncode,r.stderr)
  print("Unported capability denied",source,flush=True)
 report["denial_cases"]=len(denials)
(a.out/"results.json").write_text(json.dumps(report,indent=2)+"\n")
