#!/usr/bin/env python3
"""Verify exact release deployment ZIP using the real native Linux installer."""
import argparse
import hashlib
import json
import pathlib
import re
import subprocess
import sys
import tempfile
import zipfile

ROOT = pathlib.Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument('archive', type=pathlib.Path)
parser.add_argument('--source-commit', required=True)
parser.add_argument('--version', default='1.0.0')
args = parser.parse_args()
archive = args.archive.resolve()
assert re.fullmatch('[0-9a-f]{40}', args.source_commit)

def digest(b):
    return hashlib.sha256(b).hexdigest()

with zipfile.ZipFile(archive) as z:
    entries = [(item, z.read(item)) for item in z.infolist()]
    profile = json.loads(z.read('PROFILE.json'))
    assert profile['source_commit'] == args.source_commit
    assert profile['version'] == 'ternscript '+args.version
    assert profile['target'] == 'linux-x86_64'
    assert profile['profile'] == 'deployment'

checks = 0
with tempfile.TemporaryDirectory(prefix='tern-rcinstall-') as td:
    root = pathlib.Path(td)
    dest = root / 'versions'
    invalid = root / 'invalid'
    dest.mkdir(mode=0o700)
    invalid.mkdir(mode=0o700)
    env = {'PATH': '/usr/bin:/bin', 'LANG': 'C.UTF-8', 'HOME': td}
    def call(cmd, ok=True):
        global checks
        p = subprocess.run([str(x) for x in cmd], capture_output=True, text=True, env=env, timeout=60)
        assert (p.returncode == 0) == ok, (cmd, p.returncode, p.stdout, p.stderr)
        checks += 1
        return p
    def install(z, target, ok=True, sha=None):
        return call([sys.executable, ROOT/'scripts/install_local.py', z, '--sha256', sha or digest(z.read_bytes()), '--root', target], ok)
    cli = pathlib.Path(install(archive, dest).stdout.strip())
    assert cli.parent.name == args.version+'-deployment-compact'
    assert call([cli, '--version']).stdout.strip() == profile['version']
    call([cli, 'doctor', '--format', 'json'])
    source = root / 'main.tern'
    source.write_text('print("Hello, RC!")\n')
    app = root / 'hello'
    call([cli, 'build', source, '--profile', 'size', '-o', app])
    assert call([app]).stdout == 'Hello, RC!\n'
    original = digest(cli.read_bytes())
    install(archive, dest, False)
    install(archive, invalid, False, '0'*64)
    assert not list(invalid.iterdir())
    # Rebuild the trusted digest and internal checksum list, so malformed
    # version tests exercise the version boundary, not a bad checksum shortcut.
    for index, version in enumerate(['ternscript 1.0.1', 'ternscript 1.0.0-rc.123456', 'ternscript 1.0.0-rc.1/../x', 'ternscript 1.0.0-rc.2']):
        changed = dict(profile, version=version)
        data = {item.filename: (json.dumps(changed).encode() if item.filename=='PROFILE.json' else b) for item,b in entries if item.filename!='SHA256SUMS'}
        sums = ''.join(f'{digest(b)}  {name}\n' for name,b in sorted(data.items())).encode()
        bad = root / f'bad{index}.zip'
        with zipfile.ZipFile(bad, 'x') as z:
            for item,b in entries:
                z.writestr(item, sums if item.filename=='SHA256SUMS' else data[item.filename])
        denied = install(bad, invalid, False)
        assert ('unsupported release version' if index < 3 else 'compiler startup failed') in denied.stderr, denied.stderr
        assert not list(invalid.iterdir())
    assert digest(cli.read_bytes()) == original and len(list(dest.iterdir())) == 1
    assert source.read_text() == 'print("Hello, RC!")\n'
print(f'PASS {checks} exact native Linux release installation, version, build/run, checksum and rejection operations')
