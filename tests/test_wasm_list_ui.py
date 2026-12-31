#!/usr/bin/env python3
"""Actual compiled Wasm list event and pending API lifecycle checks."""
import os
import pathlib,tempfile,subprocess,shutil
ROOT=pathlib.Path(__file__).resolve().parents[1];CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
with tempfile.TemporaryDirectory() as d:
 p=pathlib.Path(d)
 ui=p/"ui.wasm";pending=p/"pending.wasm"
 subprocess.run([CLI,"build",ROOT/"examples/list_ui/main.tern","--target","wasm","--profile","size","-o",ui],check=True)
 shutil.copy(ROOT/"examples/persistent_notes/ui/contracts.json",p/"contracts.json")
 (p/"ternscript.toml").write_text('[permissions]\nui_dom=true\n[permissions.api_contracts.read]\ncontract="contracts.json"\nendpoint=1\n')
 (p/"main.tern").write_text('''use std.collections
use std.api
use std.ui
use std.text
fn done(status:Int,value:Text){text.print(value)}
fn start(){assert(api.get_text("read",42,done)==0)}
fn trap(){
    let v=collections.list()
    print(collections.get(v,0))
}
ui.create("root","button","start","Start")
ui.create("root","button","trap","Trap")
ui.on_click("start",start)
ui.on_click("trap",trap)
''')
 subprocess.run([CLI,"build",p/"main.tern","--target","wasm","-o",pending],check=True)
 subprocess.run(["node",ROOT/"tests/test_wasm_list_ui.mjs",ui,pending,p/"contracts.json"],check=True,timeout=20)
 # List must not become a generic API payload or callback type.
 (p/"main.tern").write_text('use std.api\nuse std.collections\nfn done(status:Int,value:List<Int>) {}\nprint(api.get("read",42,done))')
 r=subprocess.run([CLI,"check",p/"main.tern","--target","wasm"],capture_output=True,text=True)
 assert r.returncode!=0,r
print("Wasm list UI and API isolation checks passed")
