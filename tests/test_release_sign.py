#!/usr/bin/env python3
"""Actual ephemeral key signature/denial integration; no release keys."""
import pathlib,subprocess,tempfile,sys,json,hashlib
SCRIPT=pathlib.Path(__file__).resolve().parents[1]/'scripts'/'release_sign.py'
checks=0
def call(command,expected=0):
    global checks
    r=subprocess.run(list(map(str,command)),capture_output=True,text=True,timeout=15)
    assert r.returncode==expected,(command,r.returncode,r.stdout,r.stderr)
    checks+=1;return r.stdout.strip()
def tool(*a,expected=0):return call([sys.executable,SCRIPT,*a],expected)
with tempfile.TemporaryDirectory(prefix='tern-sign-test-') as d:
    root=pathlib.Path(d);release=root/'release';release.mkdir();artifact=release/'ternscript-1.0.0.zip';sbom=release/'sbom.cdx.json';artifact.write_bytes(bytes(range(256))*17);sbom.write_text('{"bomFormat":"CycloneDX"}\n')
    A=(root/'A.pem',root/'A.pub');B=(root/'B.pem',root/'B.pub')
    for priv,pub in [A,B]:
        call(['openssl','genpkey','-algorithm','ED25519','-out',priv]);call(['openssl','pkey','-in',priv,'-pubout','-out',pub]);
    pin=tool('fingerprint','--public-key',A[1]);pinb=tool('fingerprint','--public-key',B[1]);assert pin!=pinb and len(pin)==64
    manifest=release/'release.json';signature=release/'release.sig';version='1.0.0'
    def sign(man=manifest,sig=signature,artifacts=(artifact.name,sbom.name),key=A[0],expected=0):
        return tool('sign','--root',release,'--version',version,'--private-key',key,'--manifest',man,'--signature',sig,*artifacts,expected=expected)
    def verify(man=manifest,sig=signature,pub=A[1],fingerprint=pin,ver=version,expected=0):
        return tool('verify','--root',release,'--version',ver,'--manifest',man,'--signature',sig,'--public-key',pub,'--fingerprint',fingerprint,expected=expected)
    sign();verify();assert len(signature.read_bytes())==64
    raw=manifest.read_bytes();signed=signature.read_bytes();data=artifact.read_bytes()
    assert b'A.pem' not in raw
    assert hashlib.sha256(data).hexdigest() in raw.decode()
    sign(expected=1);verify(pub=B[1],expected=1);verify(fingerprint=pinb,expected=1);verify(pub=B[1],fingerprint=pinb,expected=1);verify(ver='0.9.0',expected=1)
    artifact.write_bytes(data+b'X');verify(expected=1);artifact.write_bytes(data)
    manifest.write_bytes(raw+b' ');verify(expected=1);manifest.write_bytes(raw)
    signature.write_bytes(bytes([signed[0]^1])+signed[1:]);verify(expected=1);signature.write_bytes(signed)
    signature.write_bytes(signed[:-1]);verify(expected=1);signature.write_bytes(signed);verify()
    artifact.rename(release/'original.zip');artifact.symlink_to(release/'original.zip');verify(expected=1);artifact.unlink();(release/'original.zip').rename(artifact);verify()
    sign(root/'x.json',root/'x.sig',('../escape',),expected=1)
    sign(root/'x.json',root/'x.sig',(artifact.name,artifact.name),expected=1)
    sign(root/'x.json',root/'x.sig',(artifact.name,artifact.name.upper()),expected=1)
    sign(root/'x.json',root/'x.sig',('NUL.zip',),expected=1)
    sign(root/'x.json',root/'x.json',(artifact.name,),expected=1)
    assert not (root/'x.json').exists()
    verify(ver='not-a-version',expected=1)
    unsafe_key=release/'accidental-key.pem';unsafe_key.write_bytes(A[0].read_bytes())
    sign(root/'x.json',root/'x.sig',(artifact.name,),key=unsafe_key,expected=1)
    unsafe_key.unlink()
    alias=release/'key-copy.pem';alias.hardlink_to(A[0]);sign(root/'x.json',root/'x.sig',(alias.name,),expected=1);alias.unlink()
    # A deliberately signed malformed manifest must fail independently of signature.
    def malicious(b):
        m=root/'bad.json';s=root/'bad.sig';msg=root/'message';m.write_bytes(b);msg.write_bytes(b'TernScript release manifest v1\0'+b)
        call(['openssl','pkeyutl','-sign','-rawin','-inkey',A[0],'-in',msg,'-out',s]);verify(man=m,sig=s,expected=1)
    malicious(raw.replace(b'"version":"1.0.0"', b'"version":"1.0.0","version":"1.0.0"'))
    malicious(raw.replace(artifact.name.encode(),b'../other.zip'))
    malicious(raw.replace(b'"size":4352',b'"size":true'))
    malicious(raw+b' ')
    doc=json.loads(raw);doc['artifacts'].reverse();malicious((json.dumps(doc,sort_keys=True,separators=(',',':'))+'\n').encode())
    rng=root/'other.pem';call(['openssl','genpkey','-algorithm','RSA','-pkeyopt','rsa_keygen_bits:2048','-out',rng]);sign(root/'x.json',root/'x.sig',(artifact.name,),key=rng,expected=1)
print(f'PASS {checks} actual OpenSSL/Ed25519 signature, pinned key, tamper, version and schema checks')
