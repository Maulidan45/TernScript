#!/usr/bin/env python3
"""Create a relocatable GNU thin-archive object pool from trusted local archives.
Every original object is retained byte-for-byte in archive order; dedup by SHA256.
Alternative developer installation only, not an application's runtime dependency.
"""
import argparse,hashlib,json,pathlib,shutil,subprocess,tempfile
p=argparse.ArgumentParser(description=__doc__)
p.add_argument("source",type=pathlib.Path)
p.add_argument("destination",type=pathlib.Path)
p.add_argument("--archive",action="append",default=[])
a=p.parse_args()
src=a.source.resolve(strict=True);dest=a.destination.resolve()
assert not dest.exists() and not dest.is_relative_to(src),"choose fresh destination outside source"
names=a.archive or sorted(x.name for x in src.glob("libtern_*.a"))
assert names and len(set(names))==len(names)
assert all(n.startswith("libtern_") and n.endswith(".a") and "/" not in n for n in names)
def sha(path):
 h=hashlib.sha256()
 with path.open("rb") as f:
  for data in iter(lambda:f.read(1<<20),b""):h.update(data)
 return h.hexdigest()
def call(args,cwd=None):
 return subprocess.check_output(list(map(str,args)),cwd=cwd,text=True)
dest.mkdir(parents=True);pool=dest/"objects";pool.mkdir()
report={"scope":"GNU relocatable thin archive pool, original object bytes exactly preserved","archives":{},"objects":{}}
for n in names:
 archive=src/n
 assert archive.is_file() and not archive.is_symlink()
 assert archive.open("rb").read(8)==b"!<arch>\n"
 members=call(["ar","t",archive]).splitlines()
 assert members and len(set(members))==len(members)
 assert all(pathlib.PurePosixPath(m).name==m and m.endswith(".o") for m in members)
 items=[]
 with tempfile.TemporaryDirectory(prefix="tern-object-extract.",dir=dest.parent) as d:
  root=pathlib.Path(d)
  call(["ar","x",archive],cwd=root)
  assert set(x.name for x in root.iterdir())==set(members)
  for member in members:
   f=root/member;assert f.is_file() and not f.is_symlink()
   size=f.stat().st_size;digest=sha(f);name=digest+".o"
   target=pool/name
   if target.exists():
    assert target.stat().st_size==size and sha(target)==digest
   else:
    shutil.copyfile(f,target);assert sha(target)==digest;report["objects"]["objects/"+name]={"bytes":size,"sha256":digest}
   items.append({"member":member,"object":"objects/"+name,"bytes":size,"sha256":digest})
  # Thin archive paths must be relative to the archive directory. Duplicate
  # object references within an individual library are left as duplicates.
  assert len({x["object"] for x in items})==len(items),"unexpected duplicate bytes in same archive"
  call(["ar","crsDT",n,*[x["object"] for x in items]],cwd=dest)
 thin=dest/n
 assert thin.open("rb").read(8)==b"!<thin>\n"
 actual=call(["ar","t",n],cwd=dest).splitlines()
 assert actual==[x["object"] for x in items],(n,actual[:3])
 for item in items:assert sha(dest/item["object"])==item["sha256"]
 report["archives"][n]={"original_bytes":archive.stat().st_size,"original_sha256":sha(archive),"thin_bytes":thin.stat().st_size,"thin_sha256":sha(thin),"members":items}
report["original_archive_bytes"]=sum(x["original_bytes"] for x in report["archives"].values())
report["thin_archive_bytes"]=sum(x["thin_bytes"] for x in report["archives"].values())
report["unique_object_bytes"]=sum(x["bytes"] for x in report["objects"].values())
report["object_references"]=sum(len(x["members"]) for x in report["archives"].values())
report["unique_objects"]=len(report["objects"])
(dest/"runtime-pool.json").write_text(json.dumps(report,indent=2)+"\n")
report["pool_manifest_bytes"]=(dest/"runtime-pool.json").stat().st_size
report["pool_total_file_bytes"]=report["thin_archive_bytes"]+report["unique_object_bytes"]+report["pool_manifest_bytes"]
print(json.dumps({k:v for k,v in report.items() if k not in ("objects","archives")},indent=2))
