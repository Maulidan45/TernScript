#!/usr/bin/env python3
"""Test prebuilt compiler without Cargo/Rust on PATH; existing Linux system deps."""
import json,os,pathlib,re,shutil,subprocess,tempfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
src=pathlib.Path(os.environ.get("TERN_PREBUILT",ROOT/"target/release"))
linker=pathlib.Path(os.environ["TERN_WASM_LD"]).absolute()
assert linker.is_file()
with tempfile.TemporaryDirectory(prefix="tern-dev-size.") as d:
    base=pathlib.Path(d)
    cli=base/"ternscript";shutil.copy2(src/"ternscript",cli)
    linker_copy=base/("rust-lld" if linker.name=="rust-lld" else "wasm-ld")
    shutil.copy2(linker,linker_copy)
    home=base/"home";home.mkdir()
    env={"PATH":"/usr/bin:/bin","HOME":str(home),"LC_ALL":"C","TERN_WASM_LD":str(linker_copy)}
    assert not shutil.which("rustc",path=env["PATH"]) and not shutil.which("cargo",path=env["PATH"])
    def build(source,out,target=None):
        args=[cli,"build",ROOT/source,"--profile","size","-o",base/out]
        if target:args += ["--target",target]
        r=subprocess.run(list(map(str,args)),env=env,text=True,capture_output=True,timeout=20)
        assert r.returncode==0,(r.stdout,r.stderr)
        return (base/out).stat().st_size
    report={"compiler_bytes":cli.stat().st_size,"wasm_linker_bytes":linker.stat().st_size}
    report["hello_native_bytes"]=build("examples/hello.tern","hello")
    report["hello_wasm_bytes"]=build("examples/hello.tern","hello.wasm","wasm")
    lib=base/"libtern_db.a";shutil.copy2(src/lib.name,lib)
    report["optional_db_archive_bytes"]=lib.stat().st_size
    report["sqlite_app_bytes"]=build("examples/terndb/main.tern","sqlite")
    report["postgres_app_bytes"]=build("examples/postgres/main.tern","postgres")
    redis_lib=base/"libtern_redis.a";shutil.copy2(src/redis_lib.name,redis_lib)
    report["optional_redis_archive_bytes"]=redis_lib.stat().st_size
    report["redis_app_bytes"]=build("examples/redis/main.tern","redis")
    maria_lib=base/"libtern_mariadb.a";shutil.copy2(src/maria_lib.name,maria_lib)
    report["optional_mariadb_archive_bytes"]=maria_lib.stat().st_size
    report["mariadb_app_bytes"]=build("examples/mariadb/main.tern","mariadb")
    mongo_lib=base/"libtern_mongodb.a";shutil.copy2(src/mongo_lib.name,mongo_lib)
    report["optional_mongodb_archive_bytes"]=mongo_lib.stat().st_size
    report["mongodb_app_bytes"]=build("examples/mongodb/main.tern","mongo")
    firestore_lib=base/"libtern_firestore.a";shutil.copy2(src/firestore_lib.name,firestore_lib)
    report["optional_firestore_archive_bytes"]=firestore_lib.stat().st_size
    report["firestore_app_bytes"]=build("examples/firestore/main.tern","firestore")
    report["firestore_cloud_app_bytes"]=build("examples/firestore_cloud/main.tern","firestore_cloud")
    firestore_web_lib=base/"libtern_firestore_web.a";shutil.copy2(src/firestore_web_lib.name,firestore_web_lib)
    report["optional_firestore_web_archive_bytes"]=firestore_web_lib.stat().st_size
    report["firestore_api_app_bytes"]=build("examples/firestore_api/main.tern","firestore_api")
    firestore_fail=subprocess.run([base/"firestore"],env=env,capture_output=True,text=True,timeout=4)
    assert firestore_fail.returncode==72 and "TERN-R0306" in firestore_fail.stderr

    mongo_fail=subprocess.run([base/"mongo"],env=env,capture_output=True,text=True,timeout=4)
    assert mongo_fail.returncode==72 and "TERN-R0305" in mongo_fail.stderr

    assert subprocess.check_output([base/"hello"],env=env,text=True).strip()=="Hello, World!"
    assert subprocess.check_output([base/"sqlite"],env=env|{"TERN_ALLOW_DB":"memory"},text=True)=="60\n1\n"
    fail=subprocess.run([base/"redis"],env=env,capture_output=True,text=True,timeout=3)
    assert fail.returncode==72 and "TERN-R0303" in fail.stderr
    maria_fail=subprocess.run([base/"mariadb"],env=env,capture_output=True,text=True,timeout=3)
    assert maria_fail.returncode==72 and "TERN-R0304" in maria_fail.stderr
    assert subprocess.check_output([shutil.which("node") or "node",ROOT/"targets/wasm/run.mjs",base/"hello.wasm"],env=env,text=True).strip()=="Hello, World!"
    libs=set()
    for executable in (cli,linker_copy):
        for path in re.findall(r"(?<!\S)/[^\s]+",subprocess.check_output(["ldd",executable],text=True)):
            p=pathlib.Path(path)
            if p.is_file():libs.add(p.resolve())
    report["shared_compiler_and_linker_library_count"]=len(libs)
    report["shared_compiler_and_linker_library_bytes"]=sum(p.stat().st_size for p in libs)
    report["no_duplicate_rust_llvm"]=not any("rust" in p.name and "LLVM" in p.name for p in libs)
    assert report["no_duplicate_rust_llvm"]
    report["limits"]="Prebuilt files only; existing system libLLVM, C compiler/linker and their system dependencies required. No Rust/Cargo on PATH. Standalone LLVM wasm-ld explicitly selected; compiler and linker share one system LLVM. Not a clean OS install or full compiler-source build. Database server and libpq not included."
    print(json.dumps(report,indent=2))
