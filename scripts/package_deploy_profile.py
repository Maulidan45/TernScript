#!/usr/bin/env python3
"""Package the exact current Linux compact deployment build and notices."""
import argparse
import hashlib
import json
import os
import pathlib
import re
import subprocess
import sys
import tomllib
from package_deploy_starter import ROOT, ARCHIVES, zip_bytes, select_toolchain

p=argparse.ArgumentParser(description=__doc__)
p.add_argument('output',type=pathlib.Path)
a=p.parse_args()
assert sys.platform.startswith('linux')
build=ROOT/'target/compact'
version='ternscript '+tomllib.loads((ROOT/'tools/cli/Cargo.toml').read_text())['package']['version']
assert subprocess.check_output([build/'ternscript','--version'],text=True).strip()==version
files={n:(build/n).read_bytes() for n in ('ternscript',*ARCHIVES)}
files.update({'LICENSE':(ROOT/'LICENSE').read_bytes(), 'sbom.cdx.json':(ROOT/'docs/sbom.cdx.json').read_bytes()})
assert json.loads(files['sbom.cdx.json'])['metadata']['component']['version']==version.split()[1]
for path in sorted((ROOT/'vendor').rglob('*')):
    if path.is_file() and (re.match(r'(?i)^(license|licence|copying|copyright|notice|unlicense)([-_.].*)?$',path.name) or any(x.lower() in ('licenses','licences') for x in path.relative_to(ROOT/'vendor').parts[:-1])):
        files['licenses/vendor/'+path.relative_to(ROOT/'vendor').as_posix()]=path.read_bytes()
rust=ROOT/'docs/licenses/rust-1.89.0'
assert (rust/'licenses/Apache-2.0.txt').is_file() and (rust/'licenses/MIT.txt').is_file()
for path in sorted(rust.rglob('*')):
    if path.is_file():files['licenses/rust/'+path.relative_to(rust).as_posix()]=path.read_bytes()
profile={'version':version,'target':'linux-x86_64','profile':'deployment','runtime_variant':'compact','runtime_archives':list(ARCHIVES)}
if commit:=os.environ.get('GITHUB_SHA'):
    assert re.fullmatch(r'[0-9a-f]{40}',commit)
    profile['source_commit']=commit
files['PROFILE.json']=(json.dumps(profile,indent=2)+'\n').encode()
files['SHA256SUMS']=''.join(f'{hashlib.sha256(b).hexdigest()}  {n}\n' for n,b in sorted(files.items())).encode()
raw=zip_bytes(files)
with a.output.open('xb') as f:f.write(raw)
h=hashlib.sha256(raw).hexdigest()
selected,_=select_toolchain(a.output,h)
assert selected==raw,'profile did not round trip exactly'
print(h)
