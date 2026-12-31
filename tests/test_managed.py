#!/usr/bin/env python3
"""Managed builds and fail-closed cleanup using real compiler and Linux files."""
import hashlib,json,os,pathlib,stat,subprocess,tempfile,fcntl
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
checks=0
def check(ok, detail=None):
    global checks
    assert ok,detail
    checks+=1
with tempfile.TemporaryDirectory() as d:
    root=pathlib.Path(d)
    def call(*args,ok=True,cwd=root):
        r=subprocess.run([CLI,*args],cwd=cwd,capture_output=True,timeout=30)
        check((r.returncode==0)==ok,(args,r.stdout,r.stderr))
        return r.stdout
    call("init")
    source=root/"main.tern"; manifest=root/"ternscript.toml"
    lock=root/"ternscript.lock"; lock.write_text('{"format":1,"packages":[]}')
    unmanaged=root/"main"; unmanaged.write_bytes(b"do not delete")
    sentinel=root/"sentinel"; sentinel.write_bytes(b"unchanged")
    originals={p:p.read_bytes() for p in [source,manifest,lock,unmanaged,sentinel]}
    managed=root/".tern-build"; index=managed/"index.json"
    check(b"0 managed artifacts" in call("clean"))
    check(not managed.exists())
    call("build","--managed","main.tern","-o","other",ok=False)
    call("run","--managed",ok=False)
    call("clean","--dry-run","--dry-run",ok=False)
    call("build","--managed","--managed",ok=False)
    check(not managed.exists() and not (root/"other").exists())
    for profile in ["debug","size","release"]:
        for target in ["native","wasm"]:
            call("build","--managed","--profile",profile,"--target",target)
            name=f"main-{target}-{profile}"+(".wasm" if target=="wasm" else "")
            path=managed/name
            check(path.is_file())
            check(stat.S_IMODE(path.stat().st_mode)==(0o700 if target=="native" else 0o600))
            if target=="native":
                check(subprocess.check_output([path])==b"Hello, TernScript!\n")
            else:
                check(path.read_bytes()[:4]==b"\0asm")
    check(stat.S_IMODE(managed.stat().st_mode)==0o700 and stat.S_IMODE(index.stat().st_mode)==0o600)
    def verify():
        data=json.loads(index.read_text())
        check(data["format"]==1)
        names=[r["name"] for r in data["entries"]]
        check(names==sorted(names) and len(names)==6)
        check(set(p.name for p in managed.iterdir())==set(names)|{"index.json"})
        for entry in data["entries"]:
            path=managed/entry["name"]; b=path.read_bytes()
            check(entry["bytes"]==len(b) and entry["sha256"]==hashlib.sha256(b).hexdigest() and entry["mode"]==stat.S_IMODE(path.stat().st_mode))
    verify()
    old=index.read_bytes()
    call("build","--managed")
    check(index.read_bytes()==old)
    source.write_text('print("new program")\n')
    call("build","--managed")
    check(subprocess.check_output([managed/"main-native-release"])==b"new program\n")
    check(index.read_bytes()!=old)
    verify()
    source.write_bytes(originals[source])
    before={p:p.read_bytes() for p in managed.iterdir()}
    check(b"6 managed artifacts (dry-run)" in call("clean","--dry-run"))
    check(all(p.read_bytes()==b for p,b in before.items()))
    # Every refusal preserves the existing contents, even unrelated entries.
    def deny():
        snapshot={p.name:(os.readlink(p) if p.is_symlink() else p.read_bytes() if p.is_file() else "other") for p in managed.iterdir() if not stat.S_ISFIFO(p.lstat().st_mode)}
        call("clean",ok=False); call("clean","--dry-run",ok=False); call("build","--managed",ok=False)
        check(snapshot=={p.name:(os.readlink(p) if p.is_symlink() else p.read_bytes() if p.is_file() else "other") for p in managed.iterdir() if not stat.S_ISFIFO(p.lstat().st_mode)})
        check(sentinel.read_bytes()==b"unchanged")
    rogue=managed/"unknown"; rogue.write_bytes(b"leave"); deny(); rogue.unlink()
    rogue.symlink_to(sentinel); deny(); rogue.unlink()
    rogue.mkdir(); deny(); rogue.rmdir()
    artifact=managed/"main-native-size"; original=artifact.read_bytes()
    artifact.write_bytes(original+b"tamper"); deny(); artifact.write_bytes(original)
    artifact.chmod(0o755); deny(); artifact.chmod(0o700)
    hard=root/"hard"; os.link(artifact,hard); deny(); hard.unlink()
    artifact.unlink(); artifact.symlink_to(sentinel); deny(); artifact.unlink(); artifact.write_bytes(original); artifact.chmod(0o700)
    artifact.unlink(); os.mkfifo(artifact,0o700); deny(); artifact.unlink(); artifact.write_bytes(original); artifact.chmod(0o700)
    valid=index.read_bytes()
    for invalid in [b"{}",b'{"format":1,"format":1,"entries":[]}',b'{"format":1,"entries":[],"extra":0}',b"x"*65537]:
        index.write_bytes(invalid); deny()
    for change in ["traversal","duplicate","wrong_mode","empty","unknown_field","oversize","wrong_hash"]:
        v=json.loads(valid)
        if change=="traversal":v["entries"][0]["name"]="../sentinel"
        if change=="duplicate":v["entries"].append(dict(v["entries"][0]))
        if change=="wrong_mode":v["entries"][0]["mode"]=0o777
        if change=="empty":v["entries"]=[]
        if change=="unknown_field":v["entries"][0]["extra"]=0
        if change=="oversize":v["entries"][0]["bytes"]=67108865
        if change=="wrong_hash":v["entries"][0]["sha256"]="0"*64
        index.write_text(json.dumps(v)); deny()
    index.write_bytes(valid)
    index.chmod(0o644); deny(); index.chmod(0o600)
    os.link(index,hard); deny(); hard.unlink()
    index.unlink(); deny(); index.write_bytes(valid); index.chmod(0o600)
    managed.chmod(0o755); deny(); managed.chmod(0o700)
    # Cooperative lock denies a concurrent operation without touching files.
    fd=os.open(managed,os.O_RDONLY|os.O_DIRECTORY)
    try:
        fcntl.flock(fd,fcntl.LOCK_EX|fcntl.LOCK_NB); deny()
    finally: os.close(fd)
    source.write_text("this is not valid TernScript {"); call("build","--managed",ok=False); source.write_bytes(originals[source])
    check(index.read_bytes()==valid)
    bad=root/"bad.name.tern";bad.write_bytes(originals[source]);call("build","--managed",str(bad),ok=False)
    check(index.read_bytes()==valid)
    check(b"6 managed artifacts" in call("clean"))
    check(not managed.exists() and all(p.read_bytes()==b for p,b in originals.items()))
    call("clean",str(root),"--dry-run")
    # Existing unknown directory is never adopted; symlink never followed.
    managed.mkdir(mode=0o700); (managed/"user").write_bytes(b"user")
    deny(); (managed/"user").unlink(); managed.rmdir()
    outside=root/"outside"; outside.mkdir(mode=0o700); (outside/"user").write_bytes(b"user")
    managed.symlink_to(outside,target_is_directory=True)
    call("clean",ok=False);call("build","--managed",ok=False)
    check((outside/"user").read_bytes()==b"user")
    managed.unlink()
    link=root/"alias"; link.symlink_to(outside,target_is_directory=True);call("clean",str(link),ok=False)
print(f"PASS: {checks} managed build and safe clean checks")
