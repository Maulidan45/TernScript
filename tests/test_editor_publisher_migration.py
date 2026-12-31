import importlib.util,pathlib,tempfile,hashlib,os
p=pathlib.Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location("integration",p/"scripts/install-editors.py")
m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)
pkg=p/"dist/ternscript-0.1.84.vsix"
digest=hashlib.sha256(pkg.read_bytes()).hexdigest()
with tempfile.TemporaryDirectory() as d:
  root=pathlib.Path(d);cli=root/"code";cli.write_text("fixture");cli.chmod(0o700)
  os.environ["PATH"]=d
  for outcome in ("clean","old","failure","other"):
    state={"other.vendor":"1.0.0"}; calls=[]
    if outcome in ("old","failure"):state[m.LEGACY_ID]="0.1.83"
    if outcome=="other": state[m.LEGACY_ID]="0.2.0"
    def fake(command,args):
      calls.append(args)
      if args[0]=="--list-extensions":return 0,"\n".join(k+"@"+v for k,v in state.items())
      if args[0]=="--install-extension":
        if outcome=="failure":return 1,""
        state[m.ID]="0.1.84";return 0,""
      if args[0]=="--uninstall-extension": assert args[1]==m.LEGACY_ID; assert m.ID in state; state.pop(args[1]);return 0,""
      raise AssertionError(args)
    m.run_cli=fake
    m.integrate(pkg,digest)
    assert "other.vendor" in state
    assert (m.ID in state)==(outcome!="failure")
    assert (m.LEGACY_ID in state)==(outcome in ("failure","other"))
    if outcome=="old":assert ['--uninstall-extension',m.LEGACY_ID] in calls
print("PASS 4 clean/migration/failure/newer legacy tests")
