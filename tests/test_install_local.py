#!/usr/bin/env python3
"""Real local installation, independent versions, safe archive publication."""
import hashlib
import json
import os
import pathlib
import stat
import subprocess
import sys
import tempfile
import zipfile

ROOT = pathlib.Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts/install_local.py"
old, new = (pathlib.Path(p).resolve() for p in sys.argv[1:3])
checks = 0

def call(command, success=True, env=None):
    global checks
    p = subprocess.run([str(x) for x in command], capture_output=True, text=True, timeout=60, env=env)
    assert (p.returncode == 0) == success, (command, p.returncode, p.stdout, p.stderr)
    checks += 1
    return p

def version(z):
    with zipfile.ZipFile(z) as archive:
        return json.loads(archive.read("PROFILE.json"))["version"]

def hash_file(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()

with tempfile.TemporaryDirectory(prefix="tern-install-test-") as d:
    root = pathlib.Path(d).resolve()
    installroot = root / "versions"
    installroot.mkdir(mode=0o700)
    project = root / "project"
    project.mkdir()
    hello = project / "main.tern"
    hello.write_text('print("Hello, World!")\n')
    clean_env = {"PATH": "/usr/bin:/bin", "LANG": "C.UTF-8", "HOME": str(root)}
    def install(z, dest=installroot, success=True, expected=None):
        return call([sys.executable, SCRIPT, z, "--root", dest, "--sha256", expected or hash_file(z)], success)
    first = pathlib.Path(install(old).stdout.strip())
    assert call([first, "--version"], env=clean_env).stdout.strip() == version(old)
    call([first, "doctor", "--format", "json"], env=clean_env)
    call([first, "build", hello, "-o", project / "old"], env=clean_env)
    assert call([project / "old"], env=clean_env).stdout == "Hello, World!\n"
    snapshot = hash_file(first)
    second = pathlib.Path(install(new).stdout.strip())
    assert second != first and hash_file(first) == snapshot
    assert call([second, "--version"], env=clean_env).stdout.strip() == version(new)
    call([second, "doctor", "--format", "json"], env=clean_env)
    call([second, "build", hello, "-o", project / "new"], env=clean_env)
    assert call([project / "new"], env=clean_env).stdout == "Hello, World!\n"
    assert call([first, "--version"], env=clean_env).stdout.strip() == version(old)
    install(new, success=False)
    install(new, expected="0" * 64, success=False)
    assert hash_file(first) == snapshot
    public = root / "public"; public.mkdir(mode=0o755)
    install(new, public, False)
    sym = root / "symlink"; sym.symlink_to(installroot, target_is_directory=True)
    install(new, sym, False)
    sym_archive = root / "archive-link.zip"; sym_archive.symlink_to(new)
    install(sym_archive, success=False)
    badroot = root / "invalid"; badroot.mkdir(mode=0o700)
    with zipfile.ZipFile(new) as z:
        base = [(i, z.read(i)) for i in z.infolist()]
    def bad(name, change):
        badzip = root / (name + ".zip")
        with zipfile.ZipFile(badzip, "x") as out:
            for i, data in change(base):
                out.writestr(i, data)
        install(badzip, badroot, False)
        assert not list(badroot.iterdir())
    def extra(entries, name, mode):
        i = zipfile.ZipInfo(name);i.create_system=3;i.external_attr=mode<<16
        return entries + [(i, b"bad")]
    bad("traversal", lambda e: extra(e, "../escape", stat.S_IFREG | 0o644))
    assert not (root / "escape").exists()
    bad("symlink-member", lambda e: extra(e, "evil", stat.S_IFLNK | 0o777))
    bad("duplicate", lambda e: e + [e[0]])
    bad("unlisted", lambda e: extra(e, "unexpected.txt", stat.S_IFREG | 0o644))
    bad("changed-member", lambda e: [(i, b + b"x" if i.filename == "LICENSE" else b) for i,b in e])
    bad("missing", lambda e: [(i,b) for i,b in e if i.filename != "LICENSE"])
    # Concurrent exact installs must publish at most one directory; the loser
    # cannot overwrite the earlier installation or leave staging debris.
    race=root/"race";race.mkdir(mode=0o700)
    args=[sys.executable,str(SCRIPT),str(new),"--root",str(race),"--sha256",hash_file(new)]
    a=subprocess.Popen(args,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
    b=subprocess.Popen(args,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
    results=[a.communicate(timeout=30),b.communicate(timeout=30)]
    assert sorted((a.returncode,b.returncode))==[0,1],results
    assert len(list(race.iterdir()))==1 and not list(race.glob(".tern-install-*"))
    winner=next(p for p in (a,b) if p.returncode==0)
    compiler=next(race.iterdir())/"ternscript"
    assert call([compiler,"--version"],env=clean_env).stdout.strip()==version(new)
    checks+=2
    assert not list(installroot.glob(".tern-install-*"))
    assert hello.read_text() == 'print("Hello, World!")\n'
    assert hash_file(first) == snapshot
print(f"PASS {checks} install/upgrade/doctor/native compile/run/corrupt archive denial operations; actual local Linux x86-64.")
