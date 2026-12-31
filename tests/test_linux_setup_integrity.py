#!/usr/bin/env python3
"""Offline setup regression: optimizer flags must never bypass validation."""
import hashlib
import os
import pathlib
import subprocess
import tempfile
import zipfile
import sys

def require(ok, detail):
    if not ok:
        raise SystemExit(detail)

bundle = pathlib.Path(sys.argv[1]).resolve(strict=True)
with tempfile.TemporaryDirectory(prefix="tern-setup-integrity-") as raw:
    root = pathlib.Path(raw)
    install = root / "bundle"
    install.mkdir()
    with zipfile.ZipFile(bundle) as z:
        require(all(n in {"TernScript-1.0.0-linux-x86_64.zip", "setup.sh", "setup-linux.sh", "install_local.py", "targets/wasm/run.mjs", "targets/wasm/tern-host.mjs", "README.txt", "install-editors.py", "ternscript-editor.vsix"} for n in z.namelist()), "unexpected bundle member")
        z.extractall(install)
    home = root / "home"
    home.mkdir()
    env = {**os.environ, "HOME": str(home)}
    def setup(optimized=False):
        return subprocess.run(["bash", str(install / "setup.sh")],
            env={**env, "PYTHONOPTIMIZE": "1" if optimized else "0"},
            capture_output=True, text=True, timeout=120)
    r = setup()
    require(r.returncode == 0 and "smoke tests passed" in r.stdout, "fresh install failed: "+r.stderr)
    r = setup(True)
    require(r.returncode == 0 and "smoke tests passed" in r.stdout, "optimized clean reinstall failed: "+r.stderr)
    digest = hashlib.sha256((install / "TernScript-1.0.0-linux-x86_64.zip").read_bytes()).hexdigest()
    cli = home / ".local/share/TernScript/versions" / digest / "1.0.0-all-compact/ternscript"
    launcher = home / ".local/bin/ternscript"
    original, mode = cli.read_bytes(), cli.stat().st_mode
    marker = root / "untrusted-fixture-was-executed"
    fake = f"#!/bin/sh\ntouch '{marker}'\nexit 0\n".encode()
    cli.write_bytes(fake)
    cli.chmod(0o700)
    for flag in (False, True):
        r = setup(flag)
        require(r.returncode != 0 and "Cached installation integrity check failed" in r.stderr and not marker.exists(), "tampered cached CLI executed or not rejected")
    cli.write_bytes(original)
    cli.chmod(mode)
    unrelated=b"#!/bin/sh\n# unrelated example\nexit 0\n"
    launcher.write_bytes(unrelated)
    for flag in (False, True):
        r = setup(flag)
        require(r.returncode != 0 and "Refusing to replace unrelated command" in r.stderr and launcher.read_bytes()==unrelated, "unrelated launcher overwritten or not rejected")
    print("PASS 6 Linux setup integrity checks: fresh install, optimized reinstall, tampered cache denied with both Python modes, unrelated launcher retained with both modes.")
