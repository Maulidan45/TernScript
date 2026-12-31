#!/usr/bin/env python3
"""Host simulation of Windows API contracts; not actual Windows execution."""
import os,pathlib,subprocess,tempfile
root=pathlib.Path(__file__).resolve().parents[1]
tests=root/'tests/windows_console_mock'
with tempfile.TemporaryDirectory() as d:
 exe=pathlib.Path(d)/'console'
 subprocess.run(['cc','-std=c11','-Wall','-Wextra','-Werror','-I',str(tests),str(tests/'probe.c'),str(root/'tools/cli/src/windows_console.c'),'-o',str(exe)],check=True)
 values=['','ASCII','Indonesia — café 中文 العربية 日本語 🌊','a'*4095+'🌊'+'é'*5000,'🌊'*3000,'a'*4094+'é'+'🌊'+'z'*5000]
 for mode in [{},{'REDIRECT':'1'},{'PARTIAL':'1'}]:
  for value in values:
   r=subprocess.run([exe,value],env={**os.environ,**mode},capture_output=True)
   assert r.returncode==0 and r.stdout==('before:42\n'+value+'\nafter:7\n').encode('utf-8') and not r.stderr,(mode,len(value),r.returncode,r.stderr)
 r=subprocess.run([exe,'🌊'],env={**os.environ,'FAIL':'1'},capture_output=True)
 assert r.returncode==74 and r.stderr==b'TERN-R0505: output failed\n'
 print('PASS 19 host-simulated Windows Unicode output checks (console, redirected, partial, UTF-8 boundary, failure; NOT actual Windows)')
