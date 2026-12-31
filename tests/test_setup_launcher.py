#!/usr/bin/env python3
"""Local cross-platform model test of native launcher argument forwarding."""
import json,os,pathlib,shutil,subprocess,sys,tempfile
if os.name!="posix":
    raise SystemExit("This model test uses a POSIX mock executable; actual Windows acceptance is separate.")
launcher=pathlib.Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory(prefix="tern-launcher-model-") as raw:
    root=pathlib.Path(raw)
    exe=root/"ternscript"
    shutil.copy2(launcher,exe)
    mock=root/"fake-cli"
    mock.write_text("#!"+sys.executable+"\nimport sys,os,json\nprint(json.dumps({'args':sys.argv[1:],'tools':[os.environ[k] for k in ('TERN_CLANG','TERN_WASM_CLANG','TERN_WASM_LD','TERN_NODE')]}))\nraise SystemExit(19)\n")
    mock.chmod(0o700)
    config=root/"ternscript.config"
    settings="".join(k+"="+str(mock)+"\n" for k in ("TERN_CLANG","TERN_WASM_CLANG","TERN_WASM_LD","TERN_NODE"))
    config.write_text("cli="+str(mock)+"\n"+settings)
    args=["new","my web","--literal","&",'a"b',"%PATH%"]
    r=subprocess.run([exe,*args],capture_output=True,text=True)
    assert r.returncode==19 and json.loads(r.stdout)["args"]==args and json.loads(r.stdout)["tools"]==[str(mock)]*4
    config.write_text("cli="+str(exe)+"\n"+settings)
    r=subprocess.run([exe],capture_output=True,text=True)
    assert r.returncode==1 and "recursion" in r.stderr
    config.write_text("cli="+str(mock)+"\n")
    r=subprocess.run([exe],capture_output=True,text=True)
    assert r.returncode==1 and "incomplete" in r.stderr
print("PASS 3 local launcher model checks: exact args/exit, recursion denied, incomplete setup denied")
