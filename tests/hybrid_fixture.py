"""Local synthetic mixed SSR/Wasm fixture using authored reference source."""
import pathlib,shutil,subprocess
from todo_fixture import ROOT,CLI,BASE,port,running
def fixture(root):
    root.mkdir(mode=0o700,parents=True,exist_ok=True)
    project=root/"project"
    shutil.copytree(ROOT/"examples/hybrid_fullstack",project)
    backend=port();dev=port()
    while dev==backend:dev=port()
    for name in ["server.tern","ternscript.toml"]:
        p=project/name;p.write_text(p.read_text().replace("8115",str(backend)))
    refresh(project)
    store=root/"store";store.mkdir(mode=0o700)
    env={**BASE,"TERN_ALLOW_LISTEN":f"127.0.0.1:{backend}","TERN_ALLOW_DB_STORE":"notes","TERN_DB_STORE_DIR":str(store),"TERN_HTTP_WORKERS":"4","TERN_HTTP_HANDLER_FUEL":"20000"}
    return project,backend,dev,store,env
def refresh(project):
    contract=subprocess.run([CLI,"contracts",project/"server.tern"],capture_output=True,check=True,timeout=15)
    (project/"ui/contracts.json").write_bytes(contract.stdout)
def snapshot(project):
    return {str(p.relative_to(project)):p.read_bytes() for p in project.rglob("*") if p.is_file() and not p.is_symlink()}
