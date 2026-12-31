#!/usr/bin/env python3
"""Sign on host, verify/install under emulated AArch64, run generated ELF."""
import hashlib,os,pathlib,subprocess,sys,tempfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
TOOL=ROOT.parent/'.tern-arm64-toolchain';QEMU=TOOL/'cross-root/usr/bin/qemu-aarch64';SYS=TOOL/'arm-root';CLI=ROOT/'target/aarch64-unknown-linux-gnu/release/ternscript'
env={**os.environ,'PATH':'/tmp/tern-arm64-probe/bin:'+os.environ['PATH']};checks=0

def call(args,cwd=None,ok=True,extra=None):
    global checks
    r=subprocess.run(list(map(str,args)),cwd=cwd,text=True,capture_output=True,timeout=120,env={**env,**(extra or {})})
    assert (r.returncode==0)==ok,(args,r.stdout,r.stderr);checks+=1;return r.stdout

def arm(cwd,*args,ok=True,extra=None):return call([QEMU,'-L',SYS,CLI,*args],cwd,ok,extra)
with tempfile.TemporaryDirectory(prefix='tern-arm64-pack-') as tmp:
    p=pathlib.Path(tmp);lib=p/'lib';lib.mkdir();app=p/'app';app.mkdir()
    base='[project]\nname="app"\nversion="1.0.0"\n';(app/'ternscript.toml').write_text(base);(app/'main.tern').write_text('use kit\nprint(kit.value())\n');(lib/'ternscript.toml').write_text('[project]\nname="kit"\nversion="1.2.3"\n');(lib/'main.tern').write_text('pub fn value()->Int=42\n')
    arm(lib,'pkg','pack');arc=lib/'kit-1.2.3.ternpkg';data=arc.read_bytes();key=p/'key';der=p/'key.der';manifest=lib/'manifest';sig=lib/'sig'
    call(['openssl','genpkey','-algorithm','ED25519','-out',key]);call(['openssl','pkey','-in',key,'-pubout','-outform','DER','-out',der]);pin=hashlib.sha256(der.read_bytes()).hexdigest()
    call([sys.executable,ROOT/'scripts/release_sign.py','sign','--root',lib,'--version','1.2.3','--private-key',key,'--manifest',manifest,'--signature',sig,arc.name])
    args=['pkg','install-signed',arc,'--manifest',manifest,'--signature',sig,'--public-key-der',der,'--fingerprint',pin,'--version','1.2.3']
    arc.write_bytes(data+b' ');arm(app,*args,ok=False,extra={'PATH':str(p/'empty')});assert (app/'ternscript.toml').read_text()==base and not (app/'packages').exists();arc.write_bytes(data)
    assert 'Verified publisher' in arm(app,*args,extra={'PATH':str(p/'empty')})
    exe=p/'app-bin';arm(app,'build','--locked','-o',exe);assert call([QEMU,'-L',SYS,exe])=='42\n'
print(f'PASS {checks} AArch64 QEMU signed package operations including denial, verified install without external PATH and real AArch64 output 42; not physical ARM hardware.')
