#!/usr/bin/env python3
"""Optional, user-approved editor integration. No downloads, no force, no project edits."""
import argparse, hashlib, pathlib, os, re, shutil, subprocess, sys
EDITORS = ("code", "code-insiders", "codium", "cursor", "windsurf", "antigravity-ide", "antigravity")
ID = "ternscript.ternscript"
VERSION = (0, 1, 84)
LEGACY_ID = "akalira.ternscript"
LEGACY_MAX = (0, 1, 83)

def run_cli(command, args):
    try:
        r = subprocess.run([command, *args], stdin=subprocess.DEVNULL,
                           stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                           text=True, errors="replace", timeout=60, check=False)
        return r.returncode, r.stdout
    except (OSError, subprocess.TimeoutExpired):
        return -1, ""

def installed_version(output, extension_id=ID):
    m = re.search(r"(?im)^"+re.escape(extension_id)+r"@(\d+)\.(\d+)\.(\d+)(?:\s|$)", output)
    return tuple(map(int, m.groups())) if m else None

def migrate_legacy(command, output, editor):
    legacy = installed_version(output, LEGACY_ID)
    if legacy is None or legacy > LEGACY_MAX:
        return
    if (installed_version(output) or (0, 0, 0)) < VERSION:
        return
    status, _ = run_cli(command, ["--uninstall-extension", LEGACY_ID])
    if status == 0:
        check, current = run_cli(command, ["--list-extensions", "--show-versions"])
        if check == 0 and installed_version(current, LEGACY_ID) is None and (installed_version(current) or (0,0,0)) >= VERSION:
            print(f"{editor}: previous TernScript extension migrated.")
            return
    print(f"{editor}: previous extension removal was not verified; new installation preserved.")

def integrate(package, digest):
    p = pathlib.Path(package)
    if not p.is_file() or p.is_symlink() or not re.fullmatch(r"[a-fA-F0-9]{64}", digest):
        raise ValueError("Invalid bundled editor extension")
    if hashlib.sha256(p.read_bytes()).hexdigest() != digest.lower():
        raise ValueError("Bundled editor extension checksum mismatch")
    p = p.resolve(strict=True)
    cwd = pathlib.Path.cwd()
    # Only absolute directories, never the working directory or relative PATH.
    search = os.pathsep.join(d for d in os.environ.get("PATH", "").split(os.pathsep)
                             if d and pathlib.Path(d).is_absolute() and pathlib.Path(d).resolve() != cwd)
    seen = set(); detected = 0; installed = 0; skipped = 0
    for editor in EDITORS:
        command = shutil.which(editor, path=search)
        if not command:
            continue
        real = pathlib.Path(command).resolve()
        if real in seen:
            continue
        seen.add(real); detected += 1
        status, output = run_cli(command, ["--list-extensions", "--show-versions"])
        ver = installed_version(output)
        if status != 0:
            print(f"{editor}: extension CLI unavailable; skipped."); skipped += 1; continue
        if ver is not None and ver >= VERSION:
            migrate_legacy(command, output, editor)
            print(f"{editor}: TernScript already installed ({'.'.join(map(str, ver))}); skipped."); skipped += 1; continue
        if re.search(r"(?im)^"+re.escape(ID)+r"(?:@|\s|$)", output) and ver is None:
            print(f"{editor}: unknown installed version; skipped rather than overwrite."); skipped += 1; continue
        status, _ = run_cli(command, ["--install-extension", str(p)])
        if status == 0:
            check, output = run_cli(command, ["--list-extensions", "--show-versions"])
            if check == 0 and (installed_version(output) or (0,0,0)) >= VERSION:
                migrate_legacy(command, output, editor)
                print(f"{editor}: TernScript extension installed and verified."); installed += 1; continue
        print(f"{editor}: extension installation not verified; compiler remains ready."); skipped += 1
    if not detected:
        print("No supported editor CLI found. No editor settings changed.")
    print(f"Editor integration: detected={detected}, installed={installed}, skipped={skipped}.")
    return detected, installed, skipped

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("package"); p.add_argument("sha256"); a=p.parse_args()
    try:
        integrate(a.package,a.sha256)
    except (ValueError, OSError) as e:
        print(str(e),file=sys.stderr); return 2
    return 0
if __name__ == "__main__":
    raise SystemExit(main())
