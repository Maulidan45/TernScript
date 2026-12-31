#!/usr/bin/env python3
"""Offline install of a pinned-publisher .ternpkg, using a verified private snapshot.

Requires the trusted native TernScript CLI and OpenSSL. No registry fetch,
code execution or permission grant is added; ordinary package validation
and project lock/capability rules remain authoritative.
"""
import argparse,hashlib,json,pathlib,re,subprocess,tempfile
from release_sign import Denied,ensure,verified_manifest,regular,unique,name_ok

MAX_PACKAGE_BYTES=4_000_000

def main():
    p=argparse.ArgumentParser(description=__doc__)
    for key in ('cli','project','root','package','version','manifest','signature','public-key','fingerprint'):
        p.add_argument('--'+key,required=True)
    a=p.parse_args()
    try:
        ensure(name_ok(a.package) and a.package.endswith('.ternpkg'),'expected exact .ternpkg basename')
        ensure(re.fullmatch(r'(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})',a.version),'package version must be exact X.Y.Z')
        entries=verified_manifest(a)
        matches=[e for e in entries if e['name']==a.package];ensure(len(matches)==1,'selected package not in signed manifest')
        expected=matches[0];ensure(expected['size']<=MAX_PACKAGE_BYTES,'package size exceeds existing native package limit')
        root=pathlib.Path(a.root).resolve(strict=True);ensure(root.is_dir(),'artifact directory required')
        data=regular(root/a.package,MAX_PACKAGE_BYTES,True)
        ensure(len(data)==expected['size'] and hashlib.sha256(data).hexdigest()==expected['sha256'],'package bytes mismatch')
        # Publisher's signed version must equal the internal package metadata.
        try:bundle=json.loads(data.decode('utf-8'),object_pairs_hook=unique)
        except (ValueError,RecursionError) as e:raise Denied('invalid package JSON') from e
        ensure(type(bundle) is dict and type(bundle.get('format')) is int and bundle.get('format')==1 and type(bundle.get('name')) is str and bundle.get('version')==a.version and a.package==f"{bundle['name']}-{a.version}.ternpkg",'package name/version mismatch')
        cli=pathlib.Path(a.cli).resolve(strict=True);project=pathlib.Path(a.project).resolve(strict=True)
        ensure(cli.is_file() and project.is_dir(),'trusted compiler and project directory required')
        # Snapshot exact verified bytes in a private directory on the same
        # account. No subsequent read or installation from original input.
        with tempfile.TemporaryDirectory(prefix='tern-verified-package-') as td:
            snap=pathlib.Path(td)/a.package;snap.write_bytes(data)
            try:snap.chmod(0o600)
            except OSError:pass
            print('VERIFIED publisher and exact package bytes:',a.package,flush=True)
            subprocess.run([cli,'pkg','install',snap],cwd=project,check=True,timeout=120)
    except (Denied,OSError,subprocess.SubprocessError) as e:p.exit(1,'DENIED: '+str(e)+'\n')
if __name__=='__main__':main()
