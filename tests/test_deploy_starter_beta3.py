#!/usr/bin/env python3
"""Cross-platform starter tests; optional exact installed Linux integration."""
import argparse
import hashlib
import io
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import tomllib
import zipfile

ROOT = pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT/'scripts'))
from package_deploy_starter import ARCHIVES, build, select_toolchain, zip_bytes
from install_local import InstallError


def sha(data): return hashlib.sha256(data).hexdigest()


def fixture(path, edit=None):
    elf = bytearray(64)
    elf[:6] = b'\x7fELF\x02\x01'
    elf[18:20] = b'\x3e\x00'
    files = {'ternscript': bytes(elf), 'LICENSE': b'permission notice',
             'sbom.cdx.json': b'{}', 'licenses/test/LICENSE': b'license',
             'PROFILE.json': json.dumps({'version':'ternscript '+tomllib.loads((ROOT/'tools/cli/Cargo.toml').read_text())['package']['version'],
               'target':'linux-x86_64','profile':'all','runtime_variant':'compact'}).encode(),
             'libtern_db.a': b'!<arch>\nextra',
             **{n:b'!<arch>\nfixture' for n in ARCHIVES}}
    if edit: edit(files)
    files['SHA256SUMS'] = ''.join(f'{sha(b)}  {n}\n' for n,b in sorted(files.items())).encode()
    data = zip_bytes(files)
    path.write_bytes(data)
    return sha(data)


def denied(fn):
    try: fn()
    except (InstallError, OSError, ValueError): return
    raise AssertionError('unsafe starter accepted')


def assert_bundle(out, target, example):
    with zipfile.ZipFile(out) as z:
        names = set(z.namelist())
        inner = z.read('toolchain.zip')
        assert z.read('toolchain.sha256') == f'{sha(inner)}  toolchain.zip\n'.encode()
        with zipfile.ZipFile(io.BytesIO(inner)) as t:
            sums = dict((n,h) for h,n in (l.split('  ',1) for l in t.read('SHA256SUMS').decode().splitlines()))
            assert set(sums) == set(t.namelist()) - {'SHA256SUMS'}
            assert all(sha(t.read(n)) == h for n,h in sums.items())
            assert {n for n in sums if n.endswith('.a')} == set(ARCHIVES)
            assert 'licenses/test/LICENSE' in sums or any(n.startswith('licenses/') for n in sums)
        docker = z.read('Dockerfile').decode()
        assert f'--target {target}' in docker and '@TERN_' not in docker
        assert 'sha256sum -c toolchain.sha256' in docker and 'sha256sum -c SHA256SUMS' in docker
        assert 'USER tern' in docker and 'libllvm19' not in docker.split('FROM debian:trixie-slim\n')[1]
        assert b'!toolchain.sha256' in z.read('.dockerignore')
        assert ('vercel.json' in names) == (target == 'vercel')
        assert ('railway.json' in names) == (target == 'railway')
        assert ('app/ui/main.tern' in names) == (example != 'firestore')
        assert not any('.env' in n or n.endswith(('.pem','.key')) for n in names)
        return inner


def main():
    p=argparse.ArgumentParser();p.add_argument('--toolchain',type=pathlib.Path);p.add_argument('--sha256');a=p.parse_args()
    with tempfile.TemporaryDirectory(prefix='tern-starter-') as tmp:
        td=pathlib.Path(tmp); package=td/'fixture.zip'; checksum=fixture(package)
        for target,example in [('vercel','preview'),('railway','notes'),('docker','firestore')]:
            out=td/f'{target}.zip';build(package,checksum,out,target,example);assert_bundle(out,target,example)
            denied(lambda:build(package,checksum,out,target,example))
        denied(lambda:build(package,checksum,td/'denied.zip','vercel','notes'))
        denied(lambda:select_toolchain(package,'0'*64))
        denied(lambda:select_toolchain(package,'invalid'))
        for i,edit in enumerate([
            lambda d:d.__setitem__('../escape',b'bad'),
            lambda d:d.__setitem__('/absolute',b'bad'),
            lambda d:d.__setitem__('libtern_full.a',b'!<thin>\n'),
            lambda d:d.pop('libtern_full.a'),
            lambda d:d.__setitem__('ternscript',b'MZ'),
            lambda d:d.pop('licenses/test/LICENSE'),
            lambda d:d.__setitem__('PROFILE.json',b'{"target":"windows-x86_64"}'),
            lambda d:d.__setitem__('bad\\name',b'bad'),
        ]):
            bad=td/f'bad{i}.zip';h=fixture(bad,edit);denied(lambda:select_toolchain(bad,h))
        assert not (td/'denied.zip').exists()
        print('PASS portable source starter: 3 targets, exact selective manifests, 14 negative cases')
        if a.toolchain:
            assert a.sha256 and sys.platform.startswith('linux')
            out=td/'real.zip';build(a.toolchain,a.sha256,out,'vercel','preview');raw=assert_bundle(out,'vercel','preview')
            with zipfile.ZipFile(out) as z: z.extractall(td/'starter')
            with zipfile.ZipFile(io.BytesIO(raw)) as z: z.extractall(td/'toolchain')
            cli=td/'toolchain/ternscript';cli.chmod(0o700)
            print(subprocess.check_output([cli,'--version'],text=True).strip())
            for target,example in [('vercel','deploy_preview'),('railway','deploy_notes'),('docker','deploy_firestore')]:
                dest=td/target
                source=td/'starter/app' if target=='vercel' else ROOT/'examples'/example
                subprocess.run([cli,'deploy',source,'--target',target,'-o',dest],check=True,timeout=120)
                assert (dest/'app-native').read_bytes()[:4]==b'\x7fELF'
                assert 'LLVM' not in subprocess.check_output(['ldd',dest/'app-native'],text=True)
                if target != 'docker': assert (dest/'public/app.wasm').read_bytes()[:4]==b'\0asm'
            print('PASS actual selected Linux compiler builds native/Wasm for all 3 targets; no LLVM runtime linkage')

if __name__=='__main__': main()
