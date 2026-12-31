#!/usr/bin/env python3
"""Lossless solid tar.xz or tar.zst transport of a verified source ZIP, no content changes.
Verify every regular member's SHA256, size, path and POSIX permissions.
Linux xz or zstd is a build-time prerequisite; no runtime/OS library is added.
"""
import argparse,hashlib,json,pathlib,stat,subprocess,tarfile,zipfile
p=argparse.ArgumentParser(description=__doc__)
p.add_argument("zip",type=pathlib.Path)
p.add_argument("output",type=pathlib.Path)
p.add_argument("--report",type=pathlib.Path)
a=p.parse_args()
src=a.zip.resolve(strict=True);out=a.output.resolve()
assert src!=out and not out.exists(),"choose a fresh output"
assert out.name.endswith((".tar.xz",".tar.zst"))
zst=out.name.endswith(".tar.zst")
def sha_stream(f):
 h=hashlib.sha256()
 for chunk in iter(lambda:f.read(1<<20),b""):h.update(chunk)
 return h.hexdigest()
def sha(p):
 with p.open("rb") as f:return sha_stream(f)
expected={}
with zipfile.ZipFile(src) as z:
 infos=z.infolist()
 for info in infos:
  name=info.filename;path=pathlib.PurePosixPath(name)
  mode=info.external_attr>>16
  assert not path.is_absolute() and ".." not in path.parts and not info.is_dir() and stat.S_ISREG(mode) and name not in expected
  with z.open(info) as f:expected[name]=(info.file_size,mode&0o777,sha_stream(f))
 # Similar static archives next to each other for solid dictionary reuse;
 # all other members stay in deterministic lexical order.
 ordered=sorted(infos,key=lambda i:(0 if i.filename.endswith(".a") and "/dist/" in i.filename else 1,i.filename))
 try:
  with out.open("xb") as stream:
   command=["zstd","-T2","-15","--long=27","--check","--no-progress","-c"] if zst else ["xz","-T1","-6","--lzma2=dict=64MiB","--check=sha256","-c"]
   proc=subprocess.Popen(command,stdin=subprocess.PIPE,stdout=stream)
   try:
    with tarfile.open(fileobj=proc.stdin,mode="w|",format=tarfile.PAX_FORMAT) as t:
     for info in ordered:
      member=tarfile.TarInfo(info.filename);member.size=info.file_size
      member.mode=(info.external_attr>>16)&0o777
      member.mtime=1767225600 # normalized 2026-01-01 UTC; ZIP DOS timestamps are timezone-ambiguous
      member.uid=member.gid=0
      with z.open(info) as f:t.addfile(member,f)
   finally:proc.stdin.close()
   assert proc.wait()==0,"compression failed"
  observed={}
  decoder=subprocess.Popen(["zstd","-d","-q","-c",str(out)],stdout=subprocess.PIPE) if zst else None
  try:
   with (tarfile.open(fileobj=decoder.stdout,mode="r|") if decoder else tarfile.open(out,mode="r|xz")) as t:
    for member in t:
     assert member.isfile() and member.name not in observed
     with t.extractfile(member) as f:observed[member.name]=(member.size,member.mode&0o777,sha_stream(f))
   if decoder:
    # Tar EOF is before codec EOF; drain to verify the frame checksum.
    while decoder.stdout.read(1<<20):pass
    assert decoder.wait()==0,"decode failed"
  finally:
   if decoder and decoder.poll() is None:decoder.kill();decoder.wait()
  assert observed==expected,"lossless verification failed"
 except BaseException:
  # Keep partial file for debugging; never mistake it for a verified package.
  raise
report={"scope":"lossless full archive transport only, not smaller installed files",
 "source_zip":src.name,"source_sha256":sha(src),"source_bytes":src.stat().st_size,
 "solid_archive":out.name,"solid_archive_sha256":sha(out),"solid_archive_bytes":out.stat().st_size,
 "reduction_percent":round(100*(1-out.stat().st_size/src.stat().st_size),3),
 "files_verified":len(expected),"expanded_file_bytes":sum(x[0] for x in expected.values()),
 "all_paths_sha256_sizes_permissions_identical":True,"mtime_normalized_utc":"2026-01-01T00:00:00Z"}
if a.report:a.report.open("x").write(json.dumps(report,indent=2)+"\n")
print(json.dumps(report,indent=2))
