#!/usr/bin/env python3
"""Local lock snapshots, version, integrity, denied paths and reproducible binaries."""
import hashlib,json,pathlib,subprocess,tempfile,os
ROOT=pathlib.Path(__file__).resolve().parents[1];CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
def call(root,*args,ok=True):
    r=subprocess.run([CLI,*args],cwd=root,text=True,capture_output=True,timeout=15)
    assert (r.returncode==0)==ok,(args,r)
    return r
with tempfile.TemporaryDirectory() as d:
    root=pathlib.Path(d);p=root/"packages"/"calc";p.mkdir(parents=True)
    (root/"ternscript.toml").write_text('# preserve this comment\n[project]\nname="app"\nversion="0.1.0"\n')
    (p/"ternscript.toml").write_text('[project]\nname="calc"\nversion="1.0.0"\n')
    (p/"main.tern").write_text('pub fn triple(x:Int)->Int=x*3\nfn secret()->Int=99\n')
    (root/"main.tern").write_text("use calc\nprint(calc.triple(7))")
    call(root,"run",ok=False)
    r=call(root,"pkg","add","packages/calc");assert "Added calc 1.0.0" in r.stdout
    assert "# preserve this comment" in (root/"ternscript.toml").read_text()
    lock=(root/"ternscript.lock").read_bytes()
    j=json.loads(lock);assert j["packages"][0]["source_sha256"]==hashlib.sha256((p/"main.tern").read_bytes()).hexdigest()
    assert call(root,"run","--locked").stdout=="21\n"
    assert "calc 1.0.0" in call(root,"pkg","list").stdout
    call(root,"pkg","lock");assert lock==(root/"ternscript.lock").read_bytes()
    call(root,"build","--locked","-o","one")
    call(root,"build","--locked","-o","two")
    assert (root/"one").read_bytes()==(root/"two").read_bytes(),"binary determinism check"
    # change source: lock fails closed, explicit relock after review
    (p/"main.tern").write_text('pub fn triple(x:Int)->Int=x*4\n')
    assert "TERN-E0404" in call(root,"check","--format","json",ok=False).stdout
    call(root,"pkg","lock");assert call(root,"run").stdout=="28\n"
    # tamper with lock and version
    (root/"ternscript.lock").write_text('{"format":1,"packages":[]}')
    call(root,"check",ok=False);call(root,"pkg","lock")
    (p/"ternscript.toml").write_text('[project]\nname="calc"\nversion="2.0.0"\n')
    call(root,"pkg","lock",ok=False)
    (p/"ternscript.toml").write_text('[project]\nname="calc"\nversion="1.0.0"\n[permissions]\ndatabase_memory=true')
    call(root,"pkg","lock",ok=False)
    (p/"ternscript.toml").write_text('[project]\nname="calc"\nversion="1.0.0"\n[permissions]\nnetwork_bearer=true')
    call(root,"pkg","lock",ok=False)
    (p/"ternscript.toml").write_text('[project]\nname="calc"\nversion="1.0.0"\n[permissions]\nnetwork_tls=true')
    call(root,"pkg","lock",ok=False)
    (p/"ternscript.toml").write_text('[project]\nname="calc"\nversion="1.0.0"\n')
    (p/"main.tern").write_text('use helper\npub fn triple(x:Int)->Int=x*4')
    call(root,"pkg","lock",ok=False)
    (p/"main.tern").write_text('pub fn triple(x:Int)->Int=x*4')
    call(root,"pkg","lock")
    # direct source import cannot bypass the locked namespace
    (root/"main.tern").write_text("use packages.calc.main\nprint(main.triple(7))")
    call(root,"check",ok=False)
    (root/"main.tern").write_text("use calc\nprint(calc.triple(7))")
    call(root,"pkg","remove","calc");assert p.is_dir();assert json.loads((root/"ternscript.lock").read_text())["packages"]==[]
    call(root,"run",ok=False)
    call(root,"pkg","add","../outside",ok=False)
    (root/"badlink").symlink_to(p,target_is_directory=True)
    call(root,"pkg","add","badlink",ok=False)
print("Package tests PASS: local add/list/remove/lock, comments, SHA-256 snapshot, version/permissions/import/escape rejection, byte-identical native binaries.")
with tempfile.TemporaryDirectory() as d:
    root=pathlib.Path(d);pkg=root/"lib";pkg.mkdir();app=root/"app";app.mkdir()
    (pkg/"ternscript.toml").write_text('[project]\nname="triplekit"\nversion="1.2.3"\n')
    (pkg/"main.tern").write_text("pub fn triple(a:Int)->Int=a*3\n")
    call(pkg,"pkg","pack")
    archive=pkg/"triplekit-1.2.3.ternpkg";before=archive.read_bytes()
    call(pkg,"pkg","pack");assert archive.read_bytes()==before
    (app/"ternscript.toml").write_text('[project]\nname="app"\nversion="0.1.0"\n')
    (app/"main.tern").write_text("use triplekit\nprint(triplekit.triple(14))")
    call(app,"pkg","install",str(archive.resolve()))
    assert call(app,"run","--locked").stdout=="42\n"
    call(app,"pkg","install",str(archive.resolve()),ok=False)
    call(app,"pkg","remove","triplekit")
    tampered=json.loads(before);tampered["source"]="pub fn triple(a:Int)->Int=999"
    bad=root/"tampered.ternpkg";bad.write_text(json.dumps(tampered))
    call(app,"pkg","install",str(bad.resolve()),ok=False)
    assert not json.loads((app/"ternscript.lock").read_text())["packages"]
print("Package archive PASS: deterministic pack, offline install, lock verification, duplicate and tampered archive rejection.")
