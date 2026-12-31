#!/usr/bin/env python3
"""Extract only a verified local selective ZIP, then build with no Rust/Cargo PATH."""
import hashlib,json,os,pathlib,re,shutil,stat,subprocess,sys,tempfile,zipfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
assert len(sys.argv)==3,"test_minimal.py PROFILE ZIP"
profile=sys.argv[1]
with tempfile.TemporaryDirectory(prefix="tern-min.") as d:
    root=pathlib.Path(d)
    with zipfile.ZipFile(sys.argv[2]) as z:
        assert z.testzip() is None
        names=set()
        for i in z.infolist():
            p=pathlib.PurePosixPath(i.filename)
            assert not p.is_absolute() and ".." not in p.parts and i.filename not in names
            names.add(i.filename)
            dest=root.joinpath(*p.parts);dest.parent.mkdir(parents=True,exist_ok=True)
            mode=i.external_attr>>16
            assert stat.S_ISREG(mode)
            dest.write_bytes(z.read(i));dest.chmod(mode&0o777)
    for line in (root/"SHA256SUMS").read_text().splitlines():
        digest,name=line.split("  ",1)
        assert hashlib.sha256((root/name).read_bytes()).hexdigest()==digest,name
    env={"PATH":"/usr/bin:/bin","HOME":str(root),"LC_ALL":"C","TERN_WASM_LD":os.environ["TERN_WASM_LD"]}
    assert shutil.which("rustc",path=env["PATH"]) is None
    assert shutil.which("cargo",path=env["PATH"]) is None
    cli=root/"ternscript"
    def call(args,e=env,expect=0):
        r=subprocess.run(list(map(str,args)),env=e,text=True,capture_output=True,timeout=15)
        assert (r.returncode==expect if expect==0 else r.returncode!=0),(r.returncode,r.stdout,r.stderr)
        return r
    version = call([cli,"--version"]).stdout.strip()
    assert re.fullmatch(r"ternscript (?:0\.1\.0-(?:alpha|beta)\.[0-9]{1,5}|1\.0\.0(?:-rc\.[0-9]{1,5})?)",version)
    assert version == json.loads((root/"PROFILE.json").read_text())["version"]
    assert call([cli,"run",ROOT/"examples/hello.tern"]).stdout.strip()=="Hello, World!"
    call([cli,"build",ROOT/"examples/hello.tern","--target","wasm","--profile","size","-o",root/"hello.wasm"])
    if profile in ("core","web","all"):
        demo=root/"examples/tailwind_counter"
        assert (demo/"style.css").stat().st_size<7000
        call([cli,"build",demo/"main.tern","--target","wasm","--profile","size","-o",demo/"app.wasm"])
        assert (demo/"app.wasm").read_bytes()[:4]==b"\0asm" and (demo/"app.wasm").stat().st_size<2048
        assert (demo/"main.tern").read_bytes()==(ROOT/"examples/tailwind_counter/main.tern").read_bytes()
    if profile in ("core","web","all"):
        nested=root/"examples/nested_types/main.tern"
        call([cli,"build",nested,"--profile","size","-o",root/"nested"])
        assert call([root/"nested"]).stdout=="2\n99\n20\n7\n0\n2\n0\npresent but empty\n"
        call([cli,"build",nested,"--target","wasm","--profile","size","-o",root/"nested.wasm"])
        assert (root/"nested.wasm").read_bytes()[:4]==b"\0asm"
    if profile=="core":
        r=call([cli,"build",ROOT/"examples/redis/main.tern","-o",root/"redis"],expect=1)
        assert "libtern_redis.a not found" in r.stderr,r.stderr
    elif profile=="all":
        info=json.loads((root/"PROFILE.json").read_text())
        assert info["profile"]=="all" and len(info["runtime_archives"])==10
        if info["runtime_variant"].startswith("pooled"):
            pool=json.loads((root/"runtime-pool.json").read_text())
            assert (root/"objects").is_dir()
            for name,obj in pool["objects"].items():assert hashlib.sha256((root/name).read_bytes()).hexdigest()==obj["sha256"]
            for name,arc in pool["archives"].items():
                assert (root/name).open("rb").read(8)==b"!<thin>\n"
                assert hashlib.sha256((root/name).read_bytes()).hexdigest()==arc["thin_sha256"]
        for name,source in [("tasks","examples/context_tasks/main.tern"),("sqlite","examples/terndb/main.tern"),("text","examples/text/main.tern"),("http","examples/benchmark_server/main.tern"),("users","examples/scoped_users/main.tern"),("firestore-api","examples/firestore_api/main.tern"),("postgres","examples/postgres/main.tern"),("redis","examples/redis/main.tern"),("maria","examples/mariadb/main.tern"),("mongo","examples/mongodb/main.tern"),("firestore","examples/firestore/main.tern")]:
            call([cli,"build",ROOT/source,"--profile","size","-o",root/name])
        assert call([root/"tasks"]).stdout=="60\n0\n"
        assert call([root/"sqlite"],env|{"TERN_ALLOW_DB":"memory"}).stdout=="60\n1\n"
        for app,status in (("firestore-api",72),("redis",72),("mongo",72),("maria",72),("firestore",72)):
            assert call([root/app],expect=status).returncode==status
    elif profile=="task":
        demo=root/"examples/context_tasks/main.tern"
        call([cli,"build",demo,"--profile","size","-o",root/"tasks"])
        assert call([root/"tasks"]).stdout=="60\n0\n"
        assert not (root/"libtern_full.a").exists()
        r=call([cli,"build",ROOT/"examples/terndb/main.tern","-o",root/"missing_db"],expect=1)
        assert "libtern_db.a not found" in r.stderr,r.stderr
    elif profile=="redis":
        call([cli,"build",ROOT/"examples/redis/main.tern","--profile","size","-o",root/"redis"])
        assert call([root/"redis"],expect=72).returncode==72
        r=call([cli,"build",ROOT/"examples/terndb/main.tern","-o",root/"sqlite"],expect=1)
        assert "libtern_db.a not found" in r.stderr,r.stderr
    elif profile=="users":
        demo=root/"examples/scoped_users/main.tern"
        call([cli,"build",demo,"--profile","size","-o",root/"server"])
        store=root/"private-store";store.mkdir(mode=0o700)
        r=call([root/"server"],env|{"TERN_ALLOW_LISTEN":"127.0.0.1:8140","TERN_ALLOW_DB_STORE":"users","TERN_DB_STORE_DIR":str(store)})
        assert r.stdout=="77\n" and "TLS certificate or key missing" in r.stderr
        assert not (root/"libtern_db.a").exists()
        assert not (root/"libtern_mongodb.a").exists()
    elif profile=="fullstack":
        project=root/"app"
        call([cli,"new",project,"--template","fullstack"])
        call([cli,"build-app",project,"-o",root/"app-native"])
        assert (root/"app-native").read_bytes()[:4]==b"\x7fELF"
        assert (root/"libtern_full.a").exists() and not (root/"libtern_db.a").exists()
        assert (root/"examples/todo/server.tern").is_file()
    elif profile=="hydration":
        demo=root/"examples/hydrated"
        call([cli,"build",demo/"server.tern","--profile","size","-o",root/"server"])
        call([cli,"build",demo/"ui/main.tern","--target","wasm","--profile","size","-o",root/"ui.wasm"])
        assert (root/"ui.wasm").read_bytes()[:4]==b"\0asm"
        r=call([root/"server"],env|{"TERN_ALLOW_LISTEN":"127.0.0.1:8136"})
        assert r.stdout=="77\n" and "hydration permission" in r.stderr
        assert not (root/"libtern_db.a").exists()
        assert not (root/"libtern_mongodb.a").exists()
    elif profile=="firestore-web":
        demo=root/"examples/firestore_api"
        assert (demo/"main.tern").read_bytes()==(ROOT/"examples/firestore_api/main.tern").read_bytes()
        call([cli,"build",demo/"main.tern","--profile","size","-o",root/"api"])
        r=call([root/"api"],expect=72)
        assert r.returncode==72 and "TERN-R0306" in r.stderr
        assert not (root/"libtern_db.a").exists()
        assert not (root/"libtern_mongodb.a").exists()
        r=call([cli,"build",ROOT/"examples/terndb/main.tern","-o",root/"missing_db"],expect=1)
        assert "libtern_db.a not found" in r.stderr,r.stderr
    elif profile=="firestore":
        call([cli,"build",ROOT/"examples/firestore/main.tern","--profile","size","-o",root/"firestore"])
        r=call([root/"firestore"],expect=72)
        call([cli,"build",ROOT/"examples/firestore_mutation/main.tern","--profile","size","-o",root/"firestore_mutation"])
        call([cli,"build",ROOT/"examples/firestore_cloud/main.tern","--profile","size","-o",root/"firestore_cloud"])
        cloud=call([root/"firestore_cloud"],expect=72)
        assert cloud.returncode==72 and "TERN-R0306" in cloud.stderr
        assert r.returncode==72 and "TERN-R0306" in r.stderr
        r=call([cli,"build",ROOT/"examples/terndb/main.tern","-o",root/"missing_db"],expect=1)
        assert "libtern_db.a not found" in r.stderr,r.stderr
    elif profile=="mongodb":
        call([cli,"build",ROOT/"examples/mongodb_mutation/main.tern","--profile","size","-o",root/"mongo_mutation"])
        call([cli,"build",ROOT/"examples/mongodb/main.tern","--profile","size","-o",root/"mongo"])
        r=call([root/"mongo"],expect=72)
        assert r.returncode==72 and "TERN-R0305" in r.stderr
        call([cli,"build",ROOT/"examples/terndb/main.tern","-o",root/"missing_db"],expect=1)
    elif profile=="mariadb":
        call([cli,"build",ROOT/"examples/mariadb/main.tern","--profile","size","-o",root/"mariadb"])
        assert call([root/"mariadb"],expect=72).returncode==72
        r=call([cli,"build",ROOT/"examples/terndb/main.tern","-o",root/"sqlite"],expect=1)
        assert "libtern_db.a not found" in r.stderr,r.stderr
    elif profile=="sqlite":
        assert call([cli,"run",ROOT/"examples/terndb/main.tern"],env|{"TERN_ALLOW_DB":"memory"}).stdout=="60\n1\n"
    elif profile=="web":
        call([cli,"build",ROOT/"examples/hybrid_fullstack/server.tern","--profile","size","-o",root/"server"])
        call([cli,"build",ROOT/"examples/hybrid_fullstack/ui/main.tern","--target","wasm","--profile","size","-o",root/"ui.wasm"])
        r=call([cli,"build",ROOT/"examples/redis/main.tern","-o",root/"redis"],expect=1)
        assert "libtern_redis.a not found" in r.stderr,r.stderr
    print(profile,"verified isolated prebuilt profile, no Rust/Cargo PATH; native and Wasm; optional runtime isolation PASS")
