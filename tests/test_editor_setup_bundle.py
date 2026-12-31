#!/usr/bin/env python3
"""Exercise packaged Linux setup entry point and a recognized mock editor."""
import os,pathlib,subprocess,sys,tempfile,zipfile
bundle=pathlib.Path(sys.argv[1]).resolve(strict=True)
with tempfile.TemporaryDirectory(prefix="tern setup editors ") as temp:
    root=pathlib.Path(temp); setup=root/"bundle"; setup.mkdir()
    with zipfile.ZipFile(bundle) as z:z.extractall(setup)
    home=root/"home"; home.mkdir(); bin=root/"fake editor bin"; bin.mkdir()
    state=root/"state"; state.mkdir()
    mock=bin/"code"
    mock.write_text(f"""#!{sys.executable}
import os,pathlib,sys
s=pathlib.Path(os.environ['MOCK_STATE'])
args=sys.argv[1:]
with (s/'calls').open('a') as f:f.write(repr(args)+'\\n')
if args==['--list-extensions','--show-versions']:
 if (s/'installed').exists():print('ternscript.ternscript@0.1.84')
elif len(args)==2 and args[0]=='--install-extension':
 assert pathlib.Path(args[1]).is_file()
 (s/'installed').touch()
else:raise SystemExit(2)
"""); mock.chmod(0o700)
    env={**os.environ,"HOME":str(home),"PATH":str(bin)+os.pathsep+os.environ["PATH"],"MOCK_STATE":str(state)}
    def run(*args):
        r=subprocess.run(["bash",str(setup/"setup.sh"),*args],env=env,capture_output=True,text=True,timeout=120)
        assert r.returncode==0 and "smoke tests passed" in r.stdout,(r.stdout,r.stderr)
        return r
    run(); assert not (state/"calls").exists()
    run("--no-editor-integration"); assert not (state/"calls").exists()
    r=run("--editor-integration"); assert "extension installed and verified" in r.stdout and (state/"installed").exists()
    r=run("--editor-integration"); assert "already installed" in r.stdout
    calls=(state/"calls").read_text();assert calls.count("--install-extension")==1
    p=setup/"ternscript-editor.vsix"; p.write_bytes(b"tampered package")
    r=run("--editor-integration");assert "checksum mismatch" in r.stderr and (state/"calls").read_text()==calls
print("PASS 5 packaged Linux setup editor checks: noninteractive skip, opt-out, install verified, repeat idempotent, tamper nonfatal.")
