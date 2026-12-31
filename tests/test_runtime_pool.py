#!/usr/bin/env python3
"""Prove GNU thin archive pool relocation and byte-identical linked artifacts."""
import argparse,hashlib,json,os,pathlib,shutil,subprocess,tempfile,time
ROOT=pathlib.Path(__file__).resolve().parents[1]
p=argparse.ArgumentParser(description=__doc__)
p.add_argument("--baseline",type=pathlib.Path,default=ROOT/"dist")
p.add_argument("--pool",type=pathlib.Path,required=True)
p.add_argument("--cli",type=pathlib.Path,default=ROOT/"dist/ternscript-linux-x86_64")
p.add_argument("--report",type=pathlib.Path,required=True)
a=p.parse_args()
assert not a.report.exists()
cli=a.cli.resolve(strict=True);regular=a.baseline.resolve(strict=True);pool=a.pool.resolve(strict=True)
def sha(p):
 h=hashlib.sha256()
 with p.open("rb") as f:
  for c in iter(lambda:f.read(1<<20),b""):h.update(c)
 return h.hexdigest()
manifest=json.loads((pool/"runtime-pool.json").read_text())
assert manifest["archives"] and all(sha(regular/n)==x["original_sha256"] for n,x in manifest["archives"].items())
base={k:v for k,v in os.environ.items() if not k.startswith("TERN_")}
if "TERN_WASM_LD" in os.environ:base["TERN_WASM_LD"]=os.environ["TERN_WASM_LD"]
names={"HTTP":"http","DB":"db","FULL":"full","TASK":"task","TEXT":"text","REDIS":"redis","MARIADB":"mariadb","MONGODB":"mongodb","FIRESTORE":"firestore","FIRESTORE_WEB":"firestore_web"}
apps={"hello":"examples/hello.tern","async":"examples/context_tasks/main.tern","text":"examples/text/main.tern","sqlite":"examples/terndb/main.tern","typed-http":"examples/benchmark_server/main.tern","todo":"examples/todo/server.tern","hybrid":"examples/hybrid_fullstack/server.tern","hydration":"examples/hydrated/server.tern","scoped-users":"examples/scoped_users/main.tern","firestore-api":"examples/firestore_api/main.tern","postgres":"examples/postgres/main.tern","redis":"examples/redis/main.tern","mariadb":"examples/mariadb/main.tern","mongodb":"examples/mongodb/main.tern","firestore":"examples/firestore/main.tern"}
def run(cmd,env=None,timeout=40,cwd=None):
 r=subprocess.run(list(map(str,cmd)),env=env or base,capture_output=True,text=True,timeout=timeout,cwd=cwd)
 assert r.returncode==0,(r.args,r.returncode,r.stdout[-1000:],r.stderr[-1000:])
 return r.stdout
results=[]
with tempfile.TemporaryDirectory(prefix="tern-pool-relocated.",dir=ROOT.parent) as d:
 root=pathlib.Path(d);relocated=root/"portable runtime";shutil.copytree(pool,relocated)
 assert not (relocated/"runtime-pool.json").is_symlink()
 for n,x in manifest["archives"].items():
  assert sha(relocated/n)==x["thin_sha256"]
  # Relative path resolve after relocation, all object bytes checked.
  listed=run(["ar","t",n],cwd=relocated).splitlines()
  assert listed==[i["object"] for i in x["members"]]
 for n,x in manifest["objects"].items():assert sha(relocated/n)==x["sha256"] and (relocated/n).stat().st_size==x["bytes"]
 # A relocated prebuilt compiler picks thin archives automatically with
 # no environment overrides or reference back to the original pool.
 shutil.copy2(cli,relocated/"ternscript")
 for name,source in apps.items():
  out1=root/(name+"-regular");out2=root/(name+"-pool")
  orig=base|{f"TERN_{k}_LIB":str(regular/f"libtern_{s}.a") for k,s in names.items()}
  run([cli,"build",ROOT/source,"--profile","size","-o",out1],orig,cwd=root)
  run([relocated/"ternscript","build",ROOT/source,"--profile","size","-o",out2],base,cwd=root)
  h1=sha(out1);h2=sha(out2)
  assert h1==h2,(name,h1,h2,out1.stat().st_size,out2.stat().st_size)
  results.append({"name":name,"bytes":out1.stat().st_size,"sha256":h1,"identical":True})
  print(name, "byte-identical",out1.stat().st_size,flush=True)
  if name=="hello":assert run([out2])=="Hello, World!\n"
  if name=="async":assert run([out2])=="60\n0\n"
  if name=="sqlite":assert run([out2],base|{"TERN_ALLOW_DB":"memory"})=="60\n1\n"
report={"scope":"all selected runtime objects exact; same compiler, sources, profiles and byte-identical native linked executables; Linux GNU ar/ld, not other OS","original_runtime_bytes":manifest["original_archive_bytes"],"deduplicated_runtime_bytes":sum(f.stat().st_size for f in pool.rglob("*") if f.is_file()),"original_object_references":manifest["object_references"],"unique_object_files":manifest["unique_objects"],"applications":results,"all_linked_bytes_identical":True,"relocation_verified":True}
a.report.open("x").write(json.dumps(report,indent=2)+"\n")
print("PASS",len(results),"relocated, byte-identical native examples")
