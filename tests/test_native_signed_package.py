#!/usr/bin/env python3
"""Native offline publisher verification, including real OpenSSL-generated signatures."""
import hashlib,json,os,pathlib,subprocess,sys,tempfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get('TERN_TEST_CLI',ROOT/'target/release/ternscript')).resolve()
SIGN=ROOT/'scripts/release_sign.py'; checks=0

def call(args,cwd=None,ok=True,why=None,env=None):
    global checks
    r=subprocess.run(list(map(str,args)),cwd=cwd,text=True,capture_output=True,timeout=30,env=env)
    assert (r.returncode==0)==ok,(args,r.stdout,r.stderr)
    if why:assert why in r.stdout+r.stderr,(args,r.stdout,r.stderr)
    checks+=1
    return r.stdout

def sha(b):return hashlib.sha256(b).hexdigest()
def canon(doc):return (json.dumps(doc,sort_keys=True,separators=(',',':'),ensure_ascii=True)+'\n').encode()
with tempfile.TemporaryDirectory(prefix='tern-native-signed-') as d:
    root=pathlib.Path(d);lib=root/'lib';lib.mkdir();app=root/'app';app.mkdir()
    lm='[project]\nname="packtest"\nversion="1.2.3"\n';src='pub fn value()->Int=42\n';base='[project]\nname="app"\nversion="1.0.0"\n'
    (lib/'ternscript.toml').write_text(lm);(lib/'main.tern').write_text(src)
    (app/'ternscript.toml').write_text(base);(app/'main.tern').write_text('use packtest\nprint(packtest.value())\n')
    call([CLI,'pkg','pack'],cwd=lib)
    arc=lib/'packtest-1.2.3.ternpkg';data=arc.read_bytes();man=lib/'manifest.json';sig=lib/'signature';key=root/'key.pem';pub=root/'key.der';pem=root/'key.pub'
    call(['openssl','genpkey','-algorithm','ED25519','-out',key]);call(['openssl','pkey','-in',key,'-pubout','-outform','DER','-out',pub]);call(['openssl','pkey','-in',key,'-pubout','-out',pem]);pin=sha(pub.read_bytes())
    assert call([sys.executable,SIGN,'fingerprint','--public-key',pem]).strip()==pin
    # Interoperability: use the actual existing release signer first.
    call([sys.executable,SIGN,'sign','--root',lib,'--private-key',key,'--manifest',man,'--signature',sig,'--version','1.2.3',arc.name]);good_raw=man.read_bytes();good_sig=sig.read_bytes();good_doc=json.loads(good_raw)
    def signed(raw):
        man.write_bytes(raw);message=root/'message';message.write_bytes(b'TernScript release manifest v1\0'+raw)
        call(['openssl','pkeyutl','-sign','-rawin','-inkey',key,'-in',message,'-out',sig])
    def restore():man.write_bytes(good_raw);sig.write_bytes(good_sig);arc.write_bytes(data)
    def install(*,archive=arc,manifest=man,signature=sig,public=pub,fingerprint=pin,version='1.2.3',ok=False,why=None,extra=()):
        # No external verifier or interpreter can be discovered on PATH.
        env=os.environ.copy();env['PATH']=str(root/'empty-path')
        out=call([CLI,'pkg','install-signed',archive,'--manifest',manifest,'--signature',signature,'--public-key-der',public,'--fingerprint',fingerprint,'--version',version,*extra],cwd=app,ok=ok,why=why,env=env)
        if not ok:assert (app/'ternscript.toml').read_text()==base and not (app/'packages').exists() and not (app/'ternscript.lock').exists()
        return out
    install(fingerprint='0'*64,why='fingerprint mismatch');install(version='1.2.4',why='version mismatch');install(version='+1.2.3',why='exact X.Y.Z');install(extra=('--version','1.2.3'),why='usage:')
    install(public=pem);man.write_bytes(good_raw+b' ');install(why='signature verification failed');restore()
    sig.write_bytes(bytes([good_sig[0]^1])+good_sig[1:]);install(why='signature verification failed');restore()
    sig.write_bytes(good_sig+b'\x00');install();restore();arc.write_bytes(data+b' ');install(why='bytes mismatch');restore()
    for field,path in [('archive',arc),('manifest',man),('signature',sig),('public',pub)]:
        # Keep exact archive basename so rejection is from file type, not name.
        dest=root/field;dest.mkdir();link=dest/path.name;link.symlink_to(path)
        install(**{field:link},why='regular file')
    for raw in [good_raw+b' ',good_raw.replace(b'"version":"1.2.3"',b'"version":"1.2.3","version":"1.2.3"'),b'{"format":"ternscript-release-v1","version":"1.2.3","artifacts":[]}']:
        signed(raw);install();restore()
    entry=good_doc['artifacts'][0]
    for entries in [[dict(entry,name='../evil')],[dict(entry,name='CON.ternpkg')],[dict(entry,size=True)],[dict(entry,size=2**35)],[dict(entry,sha256='A'*64)],[entry,entry],[entry,dict(entry,name=entry['name'].upper())],[dict(entry,name='z.ternpkg'),entry],[dict(entry,name='unlisted.ternpkg')]]:
        signed(canon(dict(good_doc,artifacts=entries)));install();restore()
    # Signed bytes still cannot impersonate a package version or grant capabilities.
    other=lib/'packtest-1.2.4.ternpkg';other.write_bytes(data)
    signed(canon(dict(good_doc,version='1.2.4',artifacts=[dict(entry,name=other.name)])))
    install(archive=other,version='1.2.4',why='package name or version mismatch');restore()
    bad_manifest=lm+'[permissions]\ndatabase_firestore_cloud="project-test"\n';bad=json.loads(data);bad['manifest']=bad_manifest;bad['manifest_sha256']=sha(bad_manifest.encode());new_bytes=canon(bad);arc.write_bytes(new_bytes)
    signed(canon(dict(good_doc,artifacts=[dict(entry,size=len(new_bytes),sha256=sha(new_bytes))])))
    install(why='package may not grant its own capabilities');restore()
    assert 'Verified publisher and exact package snapshot' in install(ok=True)
    assert call([CLI,'run','--locked'],cwd=app)=='42\n'
    assert json.loads((app/'ternscript.lock').read_text())['packages'][0]['version']=='1.2.3'
print(f'PASS {checks} native signing/integration operations; Ed25519 pin, hostile inputs, exact bytes, no openssl on install PATH, root grant policy and real locked output 42.')
