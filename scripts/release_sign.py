#!/usr/bin/env python3
"""Offline Ed25519 release manifest signing/verification using trusted OpenSSL.

This proves bytes of deliberately selected local artifacts and a version,
not software safety. A public-key fingerprint MUST be pinned out of band.
No network or private-key material in a repository or release archive.
"""
import argparse, hashlib, json, os, pathlib, re, stat, subprocess, tempfile

MAX_MANIFEST=65536
MAX_KEY=16384
MAX_ARTIFACTS=64
MAX_ARTIFACT_BYTES=16*1024**3
DOMAIN=b'TernScript release manifest v1\x00'
SPKI_ED25519=bytes.fromhex('302a300506032b6570032100')
NAME=re.compile(r'[A-Za-z0-9][A-Za-z0-9._-]{0,127}\Z')
VERSION=re.compile(r'(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})(?:-(?:alpha|beta|rc)\.(0|[1-9][0-9]{0,8}))?\Z')
HEX=re.compile(r'[0-9a-f]{64}\Z')

class Denied(Exception):pass

def ensure(ok,msg):
    if not ok:raise Denied(msg)

def regular(path,max_bytes,collect=False):
    # Never intentionally follow a final symlink; verify exact held file bytes.
    # An attacker controlling the containing directory or current OS account is
    # outside this offline-verification tool's threat model.
    path=pathlib.Path(path)
    before=path.lstat()
    ensure(stat.S_ISREG(before.st_mode),'expected regular file, no link: '+path.name)
    fd=os.open(path,os.O_RDONLY|getattr(os,'O_BINARY',0)|getattr(os,'O_NOFOLLOW',0)|getattr(os,'O_NONBLOCK',0))
    with os.fdopen(fd,'rb') as f:
        info=os.fstat(f.fileno())
        ensure(stat.S_ISREG(info.st_mode) and (info.st_dev,info.st_ino)==(before.st_dev,before.st_ino),'file identity changed')
        ensure(0<=info.st_size<=max_bytes,'file exceeds size cap: '+path.name)
        h=hashlib.sha256();parts=[];size=0
        while True:
            block=f.read(min(1024*1024,max_bytes-size+1))
            if not block:break
            size+=len(block);ensure(size<=max_bytes,'file exceeded size cap during read')
            h.update(block)
            if collect:parts.append(block)
        after=os.fstat(f.fileno())
        ensure(size==info.st_size==after.st_size and info.st_mtime_ns==after.st_mtime_ns and info.st_ctime_ns==after.st_ctime_ns,'file changed during read')
    return b''.join(parts) if collect else (size,h.hexdigest())

def canonical(doc):return (json.dumps(doc,sort_keys=True,separators=(',',':'),ensure_ascii=True,allow_nan=False)+'\n').encode('ascii')

def unique(pairs):
    out={}
    for k,v in pairs:
        ensure(k not in out,'duplicate JSON key');out[k]=v
    return out

def name_ok(s):
    if not isinstance(s,str) or not NAME.fullmatch(s) or s.endswith('.'):
        return False
    base=s.split('.',1)[0].upper()
    return base not in {'CON','PRN','AUX','NUL',*(f'COM{i}' for i in range(1,10)),*(f'LPT{i}' for i in range(1,10))}

def validate(doc,version):
    ensure(type(doc) is dict and set(doc)=={'format','version','artifacts'},'invalid manifest schema')
    ensure(doc['format']=='ternscript-release-v1' and type(doc['version']) is str and VERSION.fullmatch(doc['version']) and doc['version']==version,'wrong format or expected version')
    a=doc['artifacts'];ensure(type(a) is list and 1<=len(a)<=MAX_ARTIFACTS,'invalid artifact count')
    names=[]
    for entry in a:
        ensure(type(entry) is dict and set(entry)=={'name','size','sha256'},'invalid artifact entry')
        n=entry['name'];size=entry['size'];h=entry['sha256'];ensure(name_ok(n) and type(size) is int and 0<=size<=MAX_ARTIFACT_BYTES and type(h) is str and HEX.fullmatch(h),'invalid artifact fields')
        names.append(n)
    ensure(names==sorted(names) and len({n.lower() for n in names})==len(names),'unsorted or duplicate artifact names')
    return a

def run(args):
    p=subprocess.run(['openssl',*map(str,args)],stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=60)
    ensure(p.returncode==0,'OpenSSL operation failed: '+args[0]);return p.stdout

def check_pub(der):
    ensure(len(der)==44 and der.startswith(SPKI_ED25519),'Ed25519 public key required')
    return hashlib.sha256(der).hexdigest()

def pub_der(path):
    pem=regular(path,MAX_KEY,True)
    with tempfile.TemporaryDirectory(prefix='tern-public-key-') as d:
        f=pathlib.Path(d)/'pub.pem';f.write_bytes(pem)
        return run(['pkey','-pubin','-in',f,'-outform','DER'])

def create_new(path,data):
    # Never replace existing signatures/manifests, including links.
    with pathlib.Path(path).open('xb') as f:f.write(data)

def sign(a):
    ensure(VERSION.fullmatch(a.version),'invalid release version')
    root=pathlib.Path(a.root).resolve(strict=True);ensure(root.is_dir(),'artifact root must be directory')
    names=sorted(a.artifacts);ensure(1<=len(names)<=MAX_ARTIFACTS and all(map(name_ok,names)) and len({n.lower() for n in names})==len(names),'invalid/duplicate artifact name')
    ensure(pathlib.Path(a.manifest).resolve()!=pathlib.Path(a.signature).resolve(),'manifest and signature paths must differ')
    ensure(not pathlib.Path(a.manifest).exists() and not pathlib.Path(a.signature).exists(),'choose fresh output paths')
    key=pathlib.Path(a.private_key).resolve(strict=True);ensure(key.is_file(),'private key missing')
    ensure(not key.is_relative_to(root),'private key must be outside the release directory')
    entries=[]
    for n in names:
        ensure(not os.path.samefile(root/n,key),'private key cannot be a release artifact')
        size,h=regular(root/n,MAX_ARTIFACT_BYTES);entries.append({'name':n,'size':size,'sha256':h})
    doc={'format':'ternscript-release-v1','version':a.version,'artifacts':entries};validate(doc,a.version)
    raw=canonical(doc);ensure(len(raw)<=MAX_MANIFEST,'manifest exceeds limit')
    # Maintainer-supplied private key path is trusted and not copied or logged.
    # Encrypted keys can be unlocked by OpenSSL on the local terminal.
    with tempfile.TemporaryDirectory(prefix='tern-sign-') as d:
        td=pathlib.Path(d);message=td/'message';public=td/'public.der';sigfile=td/'signature'
        message.write_bytes(DOMAIN+raw)
        der=run(['pkey','-in',key,'-pubout','-outform','DER']);fingerprint=check_pub(der);public.write_bytes(der)
        sig=run(['pkeyutl','-sign','-rawin','-inkey',key,'-in',message]);ensure(len(sig)==64,'invalid Ed25519 signature size');sigfile.write_bytes(sig)
        run(['pkeyutl','-verify','-rawin','-pubin','-keyform','DER','-inkey',public,'-in',message,'-sigfile',sigfile])
    create_new(a.manifest,raw);create_new(a.signature,sig)
    print('SIGNED',a.version,len(entries),'artifacts; public key DER SHA256:',fingerprint)

def verified_manifest(a):
    """Authenticate exact manifest bytes, version and explicit trusted key pin."""
    ensure(VERSION.fullmatch(a.version) and HEX.fullmatch(a.fingerprint),'expected version and lowercase pinned fingerprint required')
    raw=regular(a.manifest,MAX_MANIFEST,True);sig=regular(a.signature,64,True);ensure(len(sig)==64,'invalid signature size')
    der=pub_der(a.public_key);ensure(check_pub(der)==a.fingerprint,'public key fingerprint mismatch')
    with tempfile.TemporaryDirectory(prefix='tern-verify-') as d:
        td=pathlib.Path(d);m=td/'message';p=td/'public.der';s=td/'signature';m.write_bytes(DOMAIN+raw);p.write_bytes(der);s.write_bytes(sig)
        run(['pkeyutl','-verify','-rawin','-pubin','-keyform','DER','-inkey',p,'-in',m,'-sigfile',s])
    try:doc=json.loads(raw.decode('ascii'),object_pairs_hook=unique,parse_constant=lambda _: (_ for _ in ()).throw(Denied('invalid JSON constant')))
    except (ValueError,RecursionError) as e:raise Denied('invalid manifest JSON') from e
    entries=validate(doc,a.version);ensure(canonical(doc)==raw,'non-canonical manifest')
    return entries

def verify(a):
    entries=verified_manifest(a)
    root=pathlib.Path(a.root).resolve(strict=True);ensure(root.is_dir(),'artifact root must be directory')
    for e in entries:
        size,h=regular(root/e['name'],MAX_ARTIFACT_BYTES);ensure(size==e['size'] and h==e['sha256'],'artifact bytes mismatch: '+e['name'])
    print('VERIFIED',a.version,len(entries),'artifacts; signature and pinned publisher fingerprint valid')

def main():
    p=argparse.ArgumentParser(description=__doc__);sub=p.add_subparsers(dest='cmd',required=True)
    f=sub.add_parser('fingerprint');f.add_argument('--public-key',required=True)
    for name in ('sign','verify'):
        q=sub.add_parser(name)
        for k in ('root','manifest','signature','version'):q.add_argument('--'+k,required=True)
        if name=='sign':q.add_argument('--private-key',required=True);q.add_argument('artifacts',nargs='+')
        else:q.add_argument('--public-key',required=True);q.add_argument('--fingerprint',required=True)
    a=p.parse_args()
    try:
        if a.cmd=='fingerprint':print(check_pub(pub_der(a.public_key)))
        elif a.cmd=='sign':sign(a)
        else:verify(a)
    except (Denied,OSError,subprocess.SubprocessError) as e:p.exit(1,'DENIED: '+str(e)+'\n')
if __name__=='__main__':main()
