import pathlib,subprocess,hashlib,json,struct,tempfile
root=pathlib.Path(__file__).resolve().parents[1];project=root
clang=root.parent/'.tern-windows-toolchain/llvm-mingw-linux/bin/clang'
emitter=root/'target/release/examples/windows_ir'
fused=root/'target/x86_64-pc-windows-gnu/compact/libtern_win_core.a'
native=['-lkernel32','-ladvapi32','-lntdll','-luserenv','-lws2_32','-ldbghelp']
cases=[(project/x,[]) for x in ['examples/windows_unicode_scalar/main.tern','examples/hello.tern','examples/calculator.tern','examples/control.tern','examples/module_project/main.tern','tests/fixtures/imported_records/main.tern','tests/language/arithmetic.tern','tests/language/nested.tern','tests/language/ownership.tern','tests/language/variants.tern']]+[(project/'examples/windows_unicode/main.tern',[fused]),(project/'tests/language/text.tern',[fused]),(project/'examples/text/main.tern',[fused]),(project/'examples/collections_dynamic/main.tern',[fused]),(project/'examples/collections_typed/main.tern',[fused]),(project/'examples/windows_memory_json/main.tern',[fused]),(project/'examples/cli/main.tern',[fused]),(project/'examples/cli/stdin/main.tern',[fused]),(project/'examples/json_parser/main.tern',[fused]),(project/'examples/async/main.tern',[fused]),(project/'examples/channels/main.tern',[fused]),(project/'examples/context_tasks/main.tern',[fused]),(root/'examples/windows_task_text/main.tern',[fused]),(root/'tests/fixtures/async_control/main.tern',[fused]),(root/'tests/fixtures/heap_loans/main.tern',[fused]),(root/'tests/fixtures/affine_option/main.tern',[fused]),(root/'tests/fixtures/affine_result/main.tern',[fused]),(root/'tests/fixtures/recursive_affine/main.tern',[fused]),(root/'tests/fixtures/owning_record/main.tern',[fused]),(root/'tests/fixtures/owning_record_nested/main.tern',[fused]),(root/'tests/fixtures/async_aggregate/main.tern',[fused]),(root/'tests/fixtures/timed_receive/main.tern',[fused]),(root/'tests/fixtures/timed_send/main.tern',[fused]),(root/'tests/fixtures/async_owned/main.tern',[fused]),(root/'tests/fixtures/text_float/main.tern',[fused])]
report={'scope':'Windows native Unicode output, IO/task cross-link proof, not actual Windows execution','archives':{p.name:{'bytes':p.stat().st_size,'sha256':hashlib.sha256(p.read_bytes()).hexdigest()} for p in (fused,)},'examples':[]}
def run(args):
 r=subprocess.run(list(map(str,args)),capture_output=True,text=True,timeout=150)
 assert r.returncode==0,(args,r.stderr[-4000:])
 return r.stdout
out=root.parent/'ternscript-alpha79-gate6-windows-unicode-cross'
out.mkdir(exist_ok=True)
with tempfile.TemporaryDirectory() as d:
 d=pathlib.Path(d)
 for i,(src,libs) in enumerate(cases):
  ll=d/f'{i}.ll';obj=d/f'{i}.o';exe=out/(str(src.relative_to(project)).replace('/','-').removesuffix('.tern')+'.exe')
  ll.write_text(run([emitter,src]))
  run([clang,'-Werror=override-module','-x','ir','-c','-Os','--target=x86_64-w64-windows-gnu',ll,'-o',obj])
  run([clang,'--target=x86_64-w64-windows-gnu','-static-libgcc','-Wl,--gc-sections','-Wl,--dynamicbase,--nxcompat,--high-entropy-va',obj,root/'tools/cli/src/windows_console.c','-Os','-ffunction-sections','-fdata-sections',*libs,*native,'-o',exe,'-s'])
  data=exe.read_bytes();off=struct.unpack_from('<I',data,0x3c)[0]
  assert data[:2]==b'MZ' and data[off:off+4]==b'PE\0\0' and struct.unpack_from('<H',data,off+4)[0]==0x8664
  assert struct.unpack_from('<H',data,off+24+70)[0]&0x160==0x160
  source=str(src.relative_to(project)) if src.is_relative_to(project) else 'fixtures/task_text.tern'
  imports=run([clang.parent/'llvm-objdump','-p',exe])
  dlls=[line.split('DLL Name:',1)[1].strip() for line in imports.splitlines() if 'DLL Name:' in line]
  allowed={'msvcrt.dll','kernel32.dll','ntdll.dll','advapi32.dll','userenv.dll','ws2_32.dll','dbghelp.dll','shell32.dll','user32.dll'}
  if 'windows_unicode_scalar' in source:
   assert 'WriteConsoleW' in imports and 'MultiByteToWideChar' in imports,imports
  assert dlls and all(x.lower() in allowed or x.lower().startswith(('api-ms-win-','ext-ms-win-')) for x in dlls),(source,dlls)
  report['examples'].append({'source':source,'exe':exe.name,'bytes':len(data),'dll_imports':dlls,'sha256':hashlib.sha256(data).hexdigest(),'archives':[lib.name for lib in libs]})
  print(source,len(data),'verified PE32+',flush=True)
 for source in ['examples/file_processing/main.tern','examples/scoped_users/main.tern','examples/terndb/main.tern','examples/ternui/counter.tern','tests/fixtures/async_fs_int/main.tern']:
  src=project/source
  assert src.exists(),source
  r=subprocess.run([emitter,src],capture_output=True,text=True)
  assert r.returncode!=0 and 'TERN-E0601' in r.stderr,(source,r.returncode,r.stderr)
  print('Unported capability denied',source,flush=True)
(out/'results.json').write_text(json.dumps(report,indent=2)+"\n")
