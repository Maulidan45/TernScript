#!/usr/bin/env python3
"""Local fixture checks for CLI integration; no real editor installation."""
import hashlib, os, pathlib, subprocess, sys, tempfile
ROOT = pathlib.Path(__file__).resolve().parents[1]
HELPER = ROOT/"scripts/install-editors.py"
VSIX = ROOT/"dist/ternscript-0.1.84.vsix"
SHA = hashlib.sha256(VSIX.read_bytes()).hexdigest()
with tempfile.TemporaryDirectory(prefix="tern editors ") as tmp:
    root=pathlib.Path(tmp)
    bindir=root/"bin path"; bindir.mkdir()
    cwd=root/"project"; cwd.mkdir()
    data=root/"state"; data.mkdir()
    mock = """#!{python}
import pathlib,sys,os
name=pathlib.Path(sys.argv[0]).name
state=pathlib.Path(os.environ['MOCK_STATE'])
args=sys.argv[1:]
with (state/'calls').open('a') as f: f.write(name+' '+repr(args)+'\\n')
if args==['--list-extensions','--show-versions']:
    if name=='windsurf': sys.exit(3)
    p=state/name
    if p.exists(): print(p.read_text())
elif len(args)==2 and args[0]=='--install-extension':
    assert pathlib.Path(args[1]).is_file()
    if name=='antigravity': sys.exit(2)
    (state/name).write_text('ternscript.ternscript@0.1.84')
else: sys.exit(4)
""".format(python=sys.executable)
    for name in ("code","cursor","windsurf","antigravity","codium","code-insiders"):
        p=bindir/name; p.write_text(mock); p.chmod(0o700)
    (data/"cursor").write_text("ternscript.ternscript@0.2.0")
    (data/"codium").write_text("ternscript.ternscript@0.1.82")
    (data/"code-insiders").write_text("ternscript.ternscript@unknown")
    def run(digest=SHA,path=str(bindir)):
        return subprocess.run([sys.executable,str(HELPER),str(VSIX),digest],
            cwd=cwd,env={**os.environ,"PATH":path,"MOCK_STATE":str(data)},capture_output=True,text=True,check=False,timeout=20)
    r=run(); assert r.returncode==0,r.stderr
    assert "detected=6, installed=2, skipped=4" in r.stdout,r.stdout
    calls=(data/"calls").read_text()
    assert "code ['--install-extension'" in calls and "codium ['--install-extension'" in calls
    assert "cursor ['--install-extension'" not in calls and "code-insiders ['--install-extension'" not in calls
    assert "windsurf ['--install-extension'" not in calls
    assert "antigravity ['--install-extension'" in calls and "antigravity: extension installation not verified" in r.stdout
    r=run(); assert r.returncode==0 and "detected=6, installed=0, skipped=6" in r.stdout
    assert (data/"cursor").read_text()=="ternscript.ternscript@0.2.0"
    before=(data/"calls").read_bytes()
    r=run("0"*64); assert r.returncode==2 and "checksum mismatch" in r.stderr
    assert (data/"calls").read_bytes()==before
    p=cwd/"code"; p.write_text(mock); p.chmod(0o700)
    r=run(path=os.pathsep.join([str(cwd),"."])); assert "detected=0" in r.stdout and (data/"calls").read_bytes()==before
print("PASS 10 Linux editor CLI model checks: safe discovery; install/verify; upgrade; no downgrade; unknown version; unsupported; failure; repeat; checksum denial; CWD ignored.")
