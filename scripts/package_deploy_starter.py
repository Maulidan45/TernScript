#!/usr/bin/env python3
"""Create a portable source starter; no host compiler or hosting credentials."""
import argparse
import hashlib
import io
import json
import os
import pathlib
import re
import stat
import zipfile
from install_local import InstallError, validate, require

ROOT = pathlib.Path(__file__).resolve().parents[1]
LIMIT = 64 * 1024 * 1024
ARCHIVES = ('libtern_http.a', 'libtern_full.a', 'libtern_firestore_web.a')
TEMPLATE = ROOT / 'tools/deploy/starter'
EXAMPLES = {'preview': 'deploy_preview', 'notes': 'deploy_notes', 'firestore': 'deploy_firestore'}
SOURCE_FILES = ('server.tern', 'ternscript.toml')
UI_FILES = ('ui/main.tern', 'ui/ternscript.toml', 'ui/index.html', 'ui/app.mjs', 'ui/style.css')


def digest(data):
    return hashlib.sha256(data).hexdigest()


def zip_bytes(files):
    out = io.BytesIO()
    with zipfile.ZipFile(out, 'w', zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for name, data in sorted(files.items()):
            info = zipfile.ZipInfo(name, (2026, 1, 1, 0, 0, 0))
            info.create_system = 3
            info.external_attr = (stat.S_IFREG | (0o755 if name == 'ternscript' else 0o644)) << 16
            z.writestr(info, data, compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)
    return out.getvalue()


def select_toolchain(path, expected):
    require(re.fullmatch(r'[0-9a-fA-F]{64}', expected) is not None, 'trusted SHA256 required')
    require(path.is_file() and not path.is_symlink(), 'regular toolchain ZIP required')
    with path.open('rb') as f:
        meta = os.fstat(f.fileno())
        require(stat.S_ISREG(meta.st_mode) and 0 < meta.st_size <= LIMIT, 'toolchain size limit')
        raw = f.read(LIMIT + 1)
    require(len(raw) == meta.st_size and digest(raw) == expected.lower(), 'toolchain SHA256 mismatch')
    with zipfile.ZipFile(io.BytesIO(raw)) as z:
        members, sums, profile, _ = validate(z, 'linux-x86_64')
        required = {'ternscript', 'LICENSE', 'sbom.cdx.json', *ARCHIVES}
        require(required <= members.keys(), 'Linux deployment archives unavailable')
        require(profile.get('runtime_variant') in ('compact', 'release'), 'ordinary runtime archives required')
        require(any(n.startswith('licenses/') for n in members), 'toolchain license notices missing')
        selected = {}
        for name, expected_hash in sums.items():
            data = z.read(name)
            require(digest(data) == expected_hash, 'member checksum mismatch')
            if name in required or name.startswith('licenses/'):
                selected[name] = data
        require(selected['ternscript'][:4] == b'\x7fELF' and selected['ternscript'][4:6] == bytes((2, 1))
                and selected['ternscript'][18:20] == bytes((62, 0)), 'not a Linux x86-64 ELF')
        require(all(selected[n].startswith(b'!<arch>\n') for n in ARCHIVES), 'runtime archive format')
        version = profile['version']
        selected_profile = {'version': version, 'target': 'linux-x86_64',
            'profile': 'deployment', 'runtime_variant': profile['runtime_variant'],
            'runtime_archives': list(ARCHIVES)}
        if isinstance(profile.get('source_commit'), str):
            require(re.fullmatch(r'[0-9a-f]{40}', profile['source_commit']) is not None, 'invalid source commit')
            selected_profile['source_commit'] = profile['source_commit']
        selected['PROFILE.json'] = (json.dumps(selected_profile, indent=2) + '\n').encode()
        selected['SHA256SUMS'] = ''.join(f'{digest(b)}  {n}\n' for n, b in sorted(selected.items())).encode('ascii')
        return zip_bytes(selected), version


def build(toolchain, expected, output, target, example):
    require(not (target == 'vercel' and example == 'notes'), 'Vercel cannot use durable local SQLite')
    raw, version = select_toolchain(toolchain, expected)
    files = {'toolchain.zip': raw, 'toolchain.sha256': f'{digest(raw)}  toolchain.zip\n'.encode('ascii')}
    for name in ('.gitignore', '.dockerignore', '.vercelignore'):
        files[name] = (TEMPLATE / name).read_bytes()
    dockerfile = (TEMPLATE / 'Dockerfile').read_text(encoding='utf-8')
    files['Dockerfile'] = dockerfile.replace('@TERN_TARGET@', target).replace('@TERN_PORT@', '80' if target == 'vercel' else '8080').encode()
    if target == 'vercel':
        files['vercel.json'] = (TEMPLATE / 'vercel.json').read_bytes()
    elif target == 'railway':
        files['railway.json'] = b'{"build":{"builder":"DOCKERFILE"}}\n'
    files['README.md'] = (TEMPLATE / 'README.md').read_text(encoding='utf-8').replace('@TERN_VERSION@', version).replace('@TERN_TARGET@', target).replace('@TERN_EXAMPLE@', example).encode()
    source = ROOT / 'examples' / EXAMPLES[example]
    for name in SOURCE_FILES + (() if example == 'firestore' else UI_FILES):
        files['app/' + name] = (source / name).read_bytes()
    data = zip_bytes(files)
    with output.open('xb') as f:
        f.write(data)
    with zipfile.ZipFile(output) as z:
        require(z.testzip() is None and set(z.namelist()) == set(files) and all(z.read(n) == b for n, b in files.items()), 'starter verification failed')
    print(f'{output}: {len(data)} bytes SHA256 {digest(data)} ({target}, {example}, {version})')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--toolchain', required=True, type=pathlib.Path)
    parser.add_argument('--sha256', required=True, help='trusted complete Linux developer ZIP SHA256')
    parser.add_argument('--output', required=True, type=pathlib.Path)
    parser.add_argument('--target', choices=('vercel', 'railway', 'docker'), default='vercel')
    parser.add_argument('--example', choices=EXAMPLES, default='preview')
    a = parser.parse_args()
    try:
        build(a.toolchain, a.sha256, a.output, a.target, a.example)
    except (InstallError, OSError, ValueError, KeyError, TypeError, zipfile.BadZipFile) as exc:
        parser.exit(1, f'TernScript starter denied: {exc}\n')


if __name__ == '__main__':
    main()
