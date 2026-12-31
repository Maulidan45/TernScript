#!/usr/bin/env python3
"""ARM64 cross-runtime proof: QEMU execution, not real ARM hardware."""
import hashlib,json,os,pathlib,struct,subprocess,tempfile
root=pathlib.Path(__file__).resolve().parents[1]
tools=root.parent/'.tern-arm64-toolchain'
qemu=tools/'cross-root/usr/bin/qemu-aarch64'
sysroot=tools/'arm-root'
cli=root/'target/aarch64-unknown-linux-gnu/release/ternscript'
archives=root/'target/aarch64-unknown-linux-gnu/compact'
env={**os.environ,'PATH':'/tmp/tern-arm64-probe/bin:'+os.environ['PATH'],'TERN_TEXT_LIB':str(archives/'libtern_text.a'),'TERN_TASK_LIB':str(archives/'libtern_task.a'),'TERN_FULL_LIB':str(archives/'libtern_full.a')}
cases=[
 ('examples/text/main.tern','TernScript — Halo, dunia 🌊\n31\n26\n',[],b'',{}),
 ('examples/collections_dynamic/main.tern','42\n100\n11\n',[],b'',{}),
 ('examples/collections_typed/main.tern','5.5\ntrue\nNo price\n',[],b'',{}),
 ('examples/windows_memory_json/main.tern','Dana\n42\ntrue\n2\n',[],b'',{}),
 ('examples/cli/main.tern','Halo TernScript\n🌊\n--literal\n',['Halo Tern','🌊','--literal'],b'',{'TERN_ALLOW_ARGS':'1'}),
 ('examples/cli/stdin/main.tern','14\n11\nHalo TernScript 🌊\n',[],'Halo Tern 🌊'.encode(),{'TERN_ALLOW_STDIN':'1'}),
 ('examples/context_tasks/main.tern','60\n0\n',[],b'',{}),
 ('tests/fixtures/async_control/main.tern','46\n0\n',[],b'',{}),
 ('tests/fixtures/heap_loans/main.tern','Halo!\n42\n',[],b'',{}),
 ('tests/fixtures/affine_option/main.tern','Halo🌊\nnone\ndropped\n42\n5.5\ntrue\n',[],b'',{}),
 ('tests/fixtures/affine_result/main.tern','Halo🌊\n42\n42\n5.5\ndiscarded\ntrue\n',[],b'',{}),
 ('tests/fixtures/recursive_affine/main.tern','nested🌊\n42\nnone\ntransfer\n23\ndiscarded\n',[],b'',{}),
 ('tests/fixtures/owning_record/main.tern','Halo🌊\n42\n5\n42\n',[],b'',{}),
 ('tests/fixtures/owning_record_nested/main.tern','first\ntrue\nnested record\nsecond\nfalse\n42\nfirst\n',[],b'',{}),
 ('tests/fixtures/async_aggregate/main.tern','async frame\n42\n0\n',[],b'',{}),
 ('tests/fixtures/timed_receive/main.tern','timeout\n42\n0\n',[],b'',{}),
 ('tests/fixtures/timed_send/main.tern','42\n0\n',[],b'',{}),
 ('tests/fixtures/async_owned/main.tern','42\n0\n75\n',[],b'',{}),
 ('tests/fixtures/text_float/main.tern','42.5\n',[],b'',{}),
]
def run(args,over=None,data=b'',status=0):
 p=subprocess.run(list(map(str,args)),input=data,capture_output=True,env={**env,**(over or {})},timeout=180)
 assert p.returncode==status,(args,p.returncode,p.stderr[-1000:]);return p.stdout
report={'scope':'Actual ARM64 Linux runtime under QEMU only (not native hardware)','cases':[]}
with tempfile.TemporaryDirectory() as tmp:
 for i,(name,expected,args,data,extra) in enumerate(cases):
  exe=pathlib.Path(tmp)/f'app{i}';src=root/name
  assert run([qemu,'-L',sysroot,cli,'check',src]).strip()==b'Check passed'
  run([qemu,'-L',sysroot,cli,'build',src,'--profile','size','-o',exe])
  pe=exe.read_bytes();assert pe[:4]==b'\x7fELF' and struct.unpack_from('<H',pe,18)[0]==183
  actual=run([qemu,'-L',sysroot,exe,*args],extra,data)
  assert actual==expected.encode(),(name,actual)
  if extra:
   assert run([qemu,'-L',sysroot,exe,*args],data=data,status=77)==b''
  report['cases'].append({'source':name,'bytes':len(pe),'sha256':hashlib.sha256(pe).hexdigest(),'exact_stdout':True,'denial_checked':bool(extra)})
  print(name,len(pe),'passed actual AArch64 ELF under QEMU',flush=True)
 # Actual scoped async file read on ARM ELF: authorized grant and denied None.
 src=root/'tests/fixtures/async_fs_int/main.tern';exe=pathlib.Path(tmp)/'async-fs-int'
 assert run([qemu,'-L',sysroot,cli,'check',src]).strip()==b'Check passed'
 run([qemu,'-L',sysroot,cli,'build',src,'--profile','size','-o',exe]);pe=exe.read_bytes();assert pe[:4]==b'\x7fELF' and struct.unpack_from('<H',pe,18)[0]==183
 # QEMU -L maps openat(AT_FDCWD,"/") to its sysroot. Anchored traversal
 # therefore needs a private, temporary guest-root path inside that sysroot;
 # don't relax the production path policy or shadow guest /tmp.
 with tempfile.TemporaryDirectory(prefix='tern-async-fs-proof.',dir=sysroot) as guest:
  private=pathlib.Path(guest);private.chmod(0o700);f=private/'input.txt';f.write_text('42');f.chmod(0o600)
  virtual='/'+private.name
  actual=run([qemu,'-L',sysroot,exe],{'TERN_ALLOW_FS_READ':'input.txt','TERN_FS_READ_DIR':virtual});assert actual==b'42\n0\n',actual
  denied=run([qemu,'-L',sysroot,exe],{'TERN_ALLOW_FS_READ':'','TERN_FS_READ_DIR':virtual});assert denied==b'none\n0\n',denied
 report['cases'].append({'source':'tests/fixtures/async_fs_int/main.tern','bytes':len(pe),'sha256':hashlib.sha256(pe).hexdigest(),'exact_stdout':True,'denial_checked':True})
 print('tests/fixtures/async_fs_int/main.tern',len(pe),'passed actual AArch64 ELF authorized and denied file I/O under QEMU',flush=True)
(root/'docs/arm64-runtime-qemu-alpha79-gate6.json').write_text(json.dumps(report,indent=2)+'\n')
