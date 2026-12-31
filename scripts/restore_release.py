#!/usr/bin/env python3
"""Restore a local TernScript checkpoint to a new directory; check safe paths and modes."""
import pathlib
import stat
import sys
import zipfile

archive = pathlib.Path(sys.argv[1]).resolve()
destination = pathlib.Path(sys.argv[2]).resolve()
if destination.exists():
    raise SystemExit("Destination already exists; refusing to overwrite")
with zipfile.ZipFile(archive) as src:
    files = src.infolist()
    seen = set()
    total = 0
    for item in files:
        path = pathlib.PurePosixPath(item.filename)
        mode = item.external_attr >> 16
        if (path.is_absolute() or len(path.parts) < 2 or path.parts[0] != "ternscript"
                or ".." in path.parts or "\\" in item.filename or path in seen
                or not stat.S_ISREG(mode) or item.is_dir()):
            raise SystemExit(f"Invalid archive member: {item.filename}")
        seen.add(path)
        total += item.file_size
        if total > 1024 * 1024 * 1024 or len(seen) > 20000:
            raise SystemExit("Archive exceeds restore limits")
    if src.testzip() is not None:
        raise SystemExit("Archive integrity verification failed")
    destination.mkdir(parents=True)
    for item in files:
        path = destination.joinpath(*pathlib.PurePosixPath(item.filename).parts[1:])
        path.parent.mkdir(parents=True, exist_ok=True)
        with src.open(item) as reader, path.open("xb") as writer:
            import shutil
            shutil.copyfileobj(reader, writer)
        path.chmod((item.external_attr >> 16) & 0o777)
print(f"Restored {len(files)} verified members into {destination}")
