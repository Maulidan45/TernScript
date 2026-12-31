#!/usr/bin/env python3
"""Read-only independent Git checkout and vendor-byte consistency verifier.

Run in a clean clone of the intended TernScript release. No network, install,
build, or file modification; checks exact bytes against committed Git blobs
and each vendored Cargo file checksum. Untracked generated outputs are outside
this check.
"""
import argparse,hashlib,json,pathlib,stat,subprocess,sys
p=argparse.ArgumentParser(description=__doc__)
p.add_argument("--root",type=pathlib.Path,default=pathlib.Path(__file__).resolve().parents[1])
p.add_argument("--json",action="store_true")
args=p.parse_args()
root=args.root.resolve(strict=True)
def git(*a):
    return subprocess.check_output(["git","-C",str(root),*a])
def digest(path,algorithm):
    h=hashlib.new(algorithm)
    with path.open("rb") as f:
        for b in iter(lambda:f.read(1<<20),b""):h.update(b)
    return h.hexdigest()
def local(name):
    path=pathlib.PurePosixPath(name)
    if path.is_absolute() or ".." in path.parts:raise ValueError("invalid repository path")
    result=root.joinpath(*path.parts)
    if result.is_symlink() or not result.is_file() or not result.resolve().is_relative_to(root):
        raise ValueError("non-regular or escaped repository file")
    return result
head=git("rev-parse","HEAD").decode().strip()
algorithm=git("rev-parse","--show-object-format").decode().strip()
assert algorithm in ("sha1","sha256")
if subprocess.run(["git","-C",str(root),"diff","--cached","--quiet","HEAD"]).returncode:
    raise SystemExit("Index differs from HEAD; use an exact committed checkout.")
tracked=0;vendor=0;bad=[]
for entry in git("ls-files","--stage","-z").split(b"\0"):
    if not entry:continue
    meta,name=entry.split(b"\t",1)
    mode,oid,stage=meta.decode().split()
    name=name.decode("utf-8")
    tracked+=1
    try:
        if stage!="0" or mode not in ("100644","100755"):raise ValueError("not a committed regular file")
        file=local(name)
        h=hashlib.new(algorithm)
        h.update(b"blob "+str(file.stat().st_size).encode()+b"\0")
        with file.open("rb") as f:
            for b in iter(lambda:f.read(1<<20),b""):h.update(b)
        if h.hexdigest()!=oid:bad.append(("git_bytes",name))
        if sys.platform!="win32" and bool(file.stat().st_mode&stat.S_IXUSR)!=(mode=="100755"):
            bad.append(("git_executable_mode",name))
    except (OSError,ValueError):
        bad.append(("git_file",name))
for index in sorted(root.glob("vendor/*/.cargo-checksum.json")):
    data=json.loads(index.read_text())
    for name,want in data["files"].items():
        vendor+=1
        rel=(index.parent.relative_to(root)/pathlib.PurePosixPath(name)).as_posix()
        try:
            if digest(local(rel),"sha256")!=want:bad.append(("cargo_checksum",rel))
        except (OSError,ValueError):bad.append(("vendor_file",rel))
if vendor==0:bad.append(("vendor_missing","vendor/*.cargo-checksum.json"))
report={"schema":"ternscript-checkout-v1","head":head,"git_hash":algorithm,"tracked_files":tracked,"vendor_files":vendor,"executable_mode_checked":sys.platform!="win32","mismatches":len(bad),"examples":bad[:20],"ok":not bad}
print(json.dumps(report,indent=2) if args.json else f"Checkout {head}: {tracked} tracked files, {vendor} vendor checksums, {len(bad)} mismatches"+(" — PASS" if not bad else " — FAIL"))
sys.exit(bool(bad))
