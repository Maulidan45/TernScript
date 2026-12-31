#!/usr/bin/env python3
"""Create a full source + verified dist checkpoint, omitting only root build outputs."""
import hashlib
import json
import pathlib
import sys
import zipfile

root = pathlib.Path(__file__).resolve().parents[1]
archive = pathlib.Path(sys.argv[1]).resolve()
assert not archive.is_relative_to(root), "archive must be outside the project"
vendor_files = 0
for checksum in (root / "vendor").glob("*/.cargo-checksum.json"):
    for filename, digest in json.loads(checksum.read_text())["files"].items():
        path = checksum.parent / filename
        if hashlib.sha256(path.read_bytes()).hexdigest() != digest:
            raise SystemExit(f"Vendor checksum mismatch: {path}")
        vendor_files += 1

names = set()
with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED, compresslevel=7, strict_timestamps=False) as out:
    for path in sorted(root.rglob("*")):
        rel = path.relative_to(root)
        # Do not exclude nested source directories named 'target' (e.g. cc).
        if rel.parts[0] in ("target", ".git") or "__pycache__" in rel.parts:
            continue
        if path.is_symlink():
            raise SystemExit(f"Unexpected symlink: {rel}")
        if path.is_file():
            name = (pathlib.Path(root.name) / rel).as_posix()
            out.write(path, name)
            names.add(name)
with zipfile.ZipFile(archive) as check:
    assert check.testzip() is None
    assert set(check.namelist()) == names
    for checksum in (root / "vendor").glob("*/.cargo-checksum.json"):
        for filename in json.loads(checksum.read_text())["files"]:
            name = (pathlib.Path(root.name) / (checksum.parent / filename).relative_to(root)).as_posix()
            assert name in names, name
    for path in (root / "dist").iterdir():
        if path.is_file():
            name = (pathlib.Path(root.name) / path.relative_to(root)).as_posix()
            assert (check.getinfo(name).external_attr >> 16) & 0o777 == path.stat().st_mode & 0o777
print(f"Archive verified: {len(names)} files, {vendor_files} vendor checksums, {archive.stat().st_size} bytes")
print(hashlib.sha256(archive.read_bytes()).hexdigest(), archive.name)
