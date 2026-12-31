#!/usr/bin/env python3
"""Real package pack/sign/verify/private snapshot install + native run."""
import pathlib,tempfile,subprocess,sys,os,json
ROOT=pathlib.Path(__file__).resolve().parents[1];CLI=pathlib.Path(os.environ.get('TERN_TEST_CLI',ROOT/'target/release/ternscript')).resolve();SIGN=ROOT/'scripts/release_sign.py';INSTALL=ROOT/'scripts/install_signed_package.py'
checks=0
def call(args,cwd=None,ok=True):
    global checks
    r=subprocess.run(list(map(str,args)),cwd=cwd,text=True,capture_output=True,timeout=30);assert (r.returncode==0)==ok,(args,r.stdout,r.stderr);checks+=1;return r.stdout.strip()
with tempfile.TemporaryDirectory(prefix='tern-signed-pkg-') as d:
    root=pathlib.Path(d);lib=root/'lib';lib.mkdir();app=root/'app';app.mkdir();key=root/'publisher.pem';pub=root/'publisher.pub'
    (lib/'ternscript.toml').write_text('[project]\nname="triplekit"\nversion="1.2.3"\n');(lib/'main.tern').write_text('pub fn triple(x:Int)->Int=x*3\n')
    (app/'ternscript.toml').write_text('[project]\nname="app"\nversion="0.1.0"\n');(app/'main.tern').write_text('use triplekit\nprint(triplekit.triple(14))\n');before=(app/'ternscript.toml').read_bytes()
    call([CLI,'pkg','pack'],cwd=lib);package='triplekit-1.2.3.ternpkg';arc=lib/package;data=arc.read_bytes();man=lib/'publisher.json';sig=lib/'publisher.sig'
    call(['openssl','genpkey','-algorithm','ED25519','-out',key]);call(['openssl','pkey','-in',key,'-pubout','-out',pub]);pin=call([sys.executable,SIGN,'fingerprint','--public-key',pub])
    def sign(manifest=man,signature=sig,version='1.2.3',names=(package,)):
        call([sys.executable,SIGN,'sign','--root',lib,'--version',version,'--private-key',key,'--manifest',manifest,'--signature',signature,*names])
    sign()
    def install(manifest=man,signature=sig,version='1.2.3',fingerprint=pin,name=package,ok=True):
        return call([sys.executable,INSTALL,'--cli',CLI,'--project',app,'--root',lib,'--package',name,'--version',version,'--manifest',manifest,'--signature',signature,'--public-key',pub,'--fingerprint',fingerprint],ok=ok)
    def unchanged():
        assert (app/'ternscript.toml').read_bytes()==before and not (app/'packages').exists() and not (app/'ternscript.lock').exists()
    install(fingerprint='0'*64,ok=False);unchanged();install(version='1.2.4',ok=False);unchanged();install(name='../'+package,ok=False);unchanged();install(name='unlisted.ternpkg',ok=False);unchanged()
    # Package tampering, even if internal archive hashes were recomputed, cannot
    # be substituted for the exact signed bytes. No project mutation on denial.
    arc.write_bytes(data+b' ');install(ok=False);unchanged();arc.write_bytes(data)
    sigdata=sig.read_bytes();sig.write_bytes(bytes([sigdata[0]^1])+sigdata[1:]);install(ok=False);unchanged();sig.write_bytes(sigdata)
    # Valid signature with version inconsistent with package internal version.
    other=lib/'triplekit-1.2.4.ternpkg';other.write_bytes(data);m2=lib/'other.json';s2=lib/'other.sig';sign(m2,s2,'1.2.4',(other.name,));install(m2,s2,'1.2.4',name=other.name,ok=False);unchanged()
    assert 'VERIFIED publisher' in install();assert call([CLI,'run','--locked'],cwd=app)=='42'
    lock=json.loads((app/'ternscript.lock').read_text());assert lock['packages'][0]['name']=='triplekit' and lock['packages'][0]['version']=='1.2.3'
    installed=(app/'ternscript.toml').read_bytes();installed_lock=(app/'ternscript.lock').read_bytes();install(ok=False);assert (app/'ternscript.toml').read_bytes()==installed and (app/'ternscript.lock').read_bytes()==installed_lock
    # Prove the installer supplies a private snapshot, not the original path:
    # our trusted local test shim corrupts the original immediately before
    # invoking the real native install, which must still see signed bytes.
    alternate=root/'second-app';alternate.mkdir();(alternate/'ternscript.toml').write_bytes(before);(alternate/'main.tern').write_text('use triplekit\nprint(triplekit.triple(14))\n')
    shim=root/'trusted-test-shim'
    shim.write_text(f'#!{sys.executable}\nimport os,sys,pathlib\npathlib.Path({str(arc)!r}).write_bytes(b"tampered after verification")\nassert pathlib.Path(sys.argv[-1]).read_bytes()=={data!r}\nos.execv({str(CLI)!r},[{str(CLI)!r},*sys.argv[1:]])\n')
    shim.chmod(0o700)
    assert 'VERIFIED publisher' in call([sys.executable,INSTALL,'--cli',shim,'--project',alternate,'--root',lib,'--package',package,'--version','1.2.3','--manifest',man,'--signature',sig,'--public-key',pub,'--fingerprint',pin])
    assert arc.read_bytes()==b'tampered after verification' and call([CLI,'run','--locked'],cwd=alternate)=='42'
print(f'PASS {checks} signed package integration operations, real native output 42, denied inputs leave project unchanged; source replacement cannot swap verified snapshot')
