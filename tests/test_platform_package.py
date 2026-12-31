#!/usr/bin/env python3
"""Exact portable package verification, real ARM target execution via QEMU."""
import hashlib,json,os,pathlib,stat,struct,subprocess,sys,tempfile,zipfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
archive=pathlib.Path(sys.argv[1]).resolve()
checks=0
def check(ok, detail=None):
 global checks
 assert ok,detail
 checks+=1
with tempfile.TemporaryDirectory(prefix="tern-portable-") as d:
 root=pathlib.Path(d)
 with zipfile.ZipFile(archive) as z:
  check(z.testzip() is None)
  names=set()
  for item in z.infolist():
   p=pathlib.PurePosixPath(item.filename)
   check(not p.is_absolute() and ".." not in p.parts and item.filename not in names and stat.S_ISREG(item.external_attr>>16),item.filename)
   names.add(item.filename)
   out=root.joinpath(*p.parts);out.parent.mkdir(parents=True,exist_ok=True);out.write_bytes(z.read(item));out.chmod(stat.S_IMODE(item.external_attr>>16))
  manifest=dict((n,h) for h,n in (x.split("  ",1) for x in z.read("SHA256SUMS").decode().splitlines()))
  check(set(manifest)==names-{"SHA256SUMS"})
  check(all(hashlib.sha256(z.read(n)).hexdigest()==h for n,h in manifest.items()))
 info=json.loads((root/"PROFILE.json").read_text())
 if info["target"]=="windows-x86_64":
  exe=root/"ternscript.exe";data=exe.read_bytes();offset=struct.unpack_from("<I",data,0x3c)[0]
  check(data[:2]==b"MZ" and data[offset:offset+4]==b"PE\0\0" and struct.unpack_from("<H",data,offset+4)[0]==0x8664)
  check((root/"libtern_win_core_windows_x86_64.a").read_bytes().startswith(b"!<arch>\n"))
  check((root/"install-windows.ps1").is_file() and (root/"test-installed-windows.ps1").is_file())
  check(exe.read_bytes()==(ROOT/"dist/ternscript-windows-x86_64-preview.exe").read_bytes())
  print(f"PASS {checks} Windows package checks (PE and exact bytes only; native PowerShell install/run unverified)")
 elif info["target"]=="linux-arm64":
  tools=ROOT.parent/".tern-arm64-toolchain"
  qemu=tools/"cross-root/usr/bin/qemu-aarch64";sysroot=tools/"arm-root";cli=root/"ternscript"
  data=cli.read_bytes();check(data[:4]==b"\x7fELF" and struct.unpack_from("<H",data,18)[0]==183)
  check(data==(ROOT/"dist/ternscript-linux-arm64-preview").read_bytes())
  env={**os.environ,"PATH":"/tmp/tern-arm64-probe/bin:"+os.environ["PATH"],"TERN_TEXT_LIB":str(root/"libtern_text.a"),
       "TERN_TASK_LIB":str(root/"libtern_task.a"),"TERN_FULL_LIB":str(root/"libtern_full.a")}
  def call(args,expect=0):
   r=subprocess.run(list(map(str,args)),env=env,capture_output=True,text=True,timeout=120)
   check(r.returncode==expect,(args,r.stdout,r.stderr))
   return r.stdout.strip()
  def arm(*args):return call([qemu,"-L",sysroot,cli,*args])
  check(arm("--version")==info["version"])
  json.loads(arm("doctor","--format","json"))
  for idx,(source,expected) in enumerate((("examples/hello.tern","Hello, World!"),("tests/fixtures/text_float/main.tern","42.5"))):
   src=root/source;out=root/f"native-{idx}"
   check(arm("check",src)=="Check passed")
   arm("build",src,"--profile","size","-o",out)
   check(out.read_bytes()[:4]==b"\x7fELF" and struct.unpack_from("<H",out.read_bytes(),18)[0]==183)
   check(call([qemu,"-L",sysroot,out])==expected)
  print(f"PASS {checks} ARM64 portable package checks, actual QEMU compiler and generated native Hello/Float execution; not physical hardware.")
 else:raise AssertionError(info)
