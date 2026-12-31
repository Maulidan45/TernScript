#!/usr/bin/env python3
"""Offline, user-local TernScript Linux developer profile installation."""
import argparse
import ctypes
import hashlib
import io
import json
import os
import pathlib
import platform
import re
import shutil
import stat
import subprocess
import tempfile
import zipfile

MAX_ARCHIVE = 256 * 1024 * 1024
MAX_EXPANDED = 512 * 1024 * 1024
MAX_FILES = 10000
MAX_MEMBER = 128 * 1024 * 1024
SAFE_SEGMENT = re.compile(r"[A-Za-z0-9._+@-]{1,128}\Z")
PROFILES = {"core", "task", "sqlite", "redis", "mariadb", "mongodb", "firestore",
            "firestore-web", "hydration", "fullstack", "arm-runtime", "users", "web", "all", "deployment"}
VARIANTS = {"release", "compact", "pooled", "pooled-compact"}

class InstallError(Exception):
    pass

def require(condition, message):
    if not condition:
        raise InstallError(message)

def checked_root(path):
    root = pathlib.Path(os.path.abspath(path))
    # Avoid silently installing into symlinked directories.
    require(root == root.resolve(strict=True), "installation root must not traverse symlinks")
    fd = os.open(root, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    meta = os.fstat(fd)
    if meta.st_uid != os.geteuid() or stat.S_IMODE(meta.st_mode) != 0o700:
        os.close(fd)
        raise InstallError("use an existing owner-only mode-0700 directory")
    return root, fd

def read_archive(path, digest):
    require(re.fullmatch(r"[a-fA-F0-9]{64}", digest) is not None, "expected SHA256 must be 64 hex digits")
    fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    try:
        s = os.fstat(fd)
        require(stat.S_ISREG(s.st_mode) and 0 < s.st_size <= MAX_ARCHIVE, "archive must be a bounded regular file")
        with os.fdopen(fd, "rb", closefd=False) as f:
            data = f.read(MAX_ARCHIVE + 1)
        require(len(data) == s.st_size and hashlib.sha256(data).hexdigest() == digest.lower(),
                "archive SHA256 mismatch")
        return data
    finally:
        os.close(fd)

def validate(z, target):
    infos = z.infolist()
    require(1 <= len(infos) <= MAX_FILES, "file-count limit")
    members = {}
    total = 0
    for member in infos:
        name = member.filename
        parts = name.split("/")
        require(name == member.orig_filename and len(name) <= 512 and
                len(parts) <= 16 and all(SAFE_SEGMENT.fullmatch(p) and p not in (".", "..") for p in parts),
                "unsafe archive path")
        require(name not in members and member.create_system == 3 and
                stat.S_ISREG(member.external_attr >> 16) and not member.flag_bits & 1 and
                member.compress_type in (zipfile.ZIP_STORED, zipfile.ZIP_DEFLATED),
                "duplicate, encrypted or non-regular archive member")
        mode = stat.S_IMODE(member.external_attr >> 16)
        require(mode == (0o755 if name == "ternscript" else 0o644),
                "unexpected executable or archive mode")
        total += member.file_size
        require(0 <= member.file_size <= MAX_MEMBER and total <= MAX_EXPANDED, "expanded size limit")
        members[name] = member
    require({"ternscript", "PROFILE.json", "SHA256SUMS", "LICENSE"} <= members.keys(), "package files missing")
    for name in members:
        require(not any("/".join(name.split("/")[:n]) in members for n in range(1, len(name.split("/")))),
                "archive file/directory collision")
    require(members["PROFILE.json"].file_size <= 65536 and members["SHA256SUMS"].file_size <= 2 * 1024 * 1024,
            "metadata too large")
    sums = {}
    for line in z.read("SHA256SUMS").decode("ascii").splitlines():
        h, sep, name = line.partition("  ")
        require(bool(sep) and re.fullmatch(r"[0-9a-f]{64}", h) and name not in sums, "invalid checksum manifest")
        sums[name] = h
    require(set(sums) == set(members) - {"SHA256SUMS"}, "manifest must cover exact files")
    info = json.loads(z.read("PROFILE.json"))
    require(isinstance(info, dict) and info.get("profile") in PROFILES and info.get("runtime_variant") in VARIANTS,
            "unsupported developer profile")
    require(info.get("target", "linux-x86_64") == target, "package architecture mismatch")
    version = re.fullmatch(r"ternscript ((?:0\.1\.0-(?:alpha|beta)\.[0-9]{1,5}|1\.0\.0(?:-rc\.[0-9]{1,5})?))", str(info.get("version")))
    require(version is not None, "unsupported release version")
    name = f'{version.group(1)}-{info["profile"]}-{info["runtime_variant"]}'
    return members, sums, info, name

def publish_noreplace(fd, source, final):
    libc = ctypes.CDLL(None, use_errno=True)
    fn = getattr(libc, "renameat2", None)
    require(fn is not None, "atomic no-replace publication is unavailable")
    fn.argtypes = [ctypes.c_int, ctypes.c_char_p, ctypes.c_int, ctypes.c_char_p, ctypes.c_uint]
    fn.restype = ctypes.c_int
    if fn(fd, os.fsencode(source), fd, os.fsencode(final), 1) != 0:
        raise OSError(ctypes.get_errno(), "cannot publish new version without overwrite", final)

def install(archive, digest, root):
    machine = platform.machine()
    require(platform.system() == "Linux" and machine in ("x86_64", "AMD64", "aarch64", "arm64"), "Linux x86-64 or ARM64 only")
    target = "linux-arm64" if machine in ("aarch64", "arm64") else "linux-x86_64"
    data = read_archive(archive, digest)
    path, fd = checked_root(root)
    stage = None
    try:
        with zipfile.ZipFile(io.BytesIO(data)) as z:
            members, sums, info, name = validate(z, target)
            anchor = pathlib.Path(f"/proc/self/fd/{fd}")
            require(not os.path.lexists(anchor / name), "version already installed")
            stage = pathlib.Path(tempfile.mkdtemp(prefix=".tern-install-", dir=anchor))
            for key, member in sorted(members.items()):
                target = stage / key
                target.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
                sha = hashlib.sha256()
                with z.open(member) as src, target.open("xb") as dest:
                    while block := src.read(1024 * 1024):
                        sha.update(block)
                        dest.write(block)
                    dest.flush()
                    os.fchmod(dest.fileno(), 0o700 if key == "ternscript" else 0o600)
                    os.fsync(dest.fileno())
                require(key == "SHA256SUMS" or sha.hexdigest() == sums[key], "member checksum mismatch")
            # Verify candidate starts before publishing. This is trusted code
            # only after the caller-supplied complete archive digest matches.
            proc = subprocess.run([stage / "ternscript", "--version"], pass_fds=(fd,),
                                  capture_output=True, text=True, timeout=15,
                                  env={"PATH": "/usr/bin:/bin", "LANG": "C.UTF-8"})
            require(proc.returncode == 0 and proc.stdout.strip() == info["version"],
                    "compiler startup failed (check system LLVM19/glibc)")
            # Flush files and directories before the atomic publication.
            for directory, _, _ in os.walk(stage, topdown=False):
                d = os.open(directory, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
                try:
                    os.fsync(d)
                finally:
                    os.close(d)
            require(os.stat(path, follow_symlinks=False).st_ino == os.fstat(fd).st_ino and
                    os.stat(path, follow_symlinks=False).st_dev == os.fstat(fd).st_dev,
                    "install root changed during preparation")
            publish_noreplace(fd, stage.name, name)
            stage = None
            os.fsync(fd)
            print(path / name / "ternscript")
    finally:
        if stage is not None:
            shutil.rmtree(stage)
        os.close(fd)

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=pathlib.Path)
    parser.add_argument("--sha256", required=True, help="trusted SHA256 of the complete release archive")
    parser.add_argument("--root", required=True, type=pathlib.Path, help="existing mode-0700 version root")
    args = parser.parse_args()
    try:
        install(args.archive, args.sha256, args.root)
    except (InstallError, OSError, ValueError, KeyError, TypeError, RuntimeError, zipfile.BadZipFile,
            subprocess.SubprocessError) as exc:
        parser.exit(1, f"TernScript install denied: {exc}\n")

if __name__ == "__main__":
    main()
