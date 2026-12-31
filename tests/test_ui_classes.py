#!/usr/bin/env python3
"""Compile-time literal class policy; actual native/wasm target and permission gates."""
import os,pathlib,subprocess,tempfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
checks=0
def check(ok,detail=""):
    global checks
    assert ok,detail
    checks+=1
def run(args):
    return subprocess.run(list(map(str,args)),capture_output=True,text=True,timeout=20)
with tempfile.TemporaryDirectory(prefix="ternclass.") as tmp:
    p=pathlib.Path(tmp)
    source=p/"main.tern";manifest=p/"ternscript.toml"
    manifest.write_text("[permissions]\nui_dom=true\n")
    def test(code,*args):
        source.write_text(code)
        return run([CLI,"check",source,*args])
    def code(id,cls):
        import json
        return "use std.ui\nui.set_classes("+json.dumps(id,ensure_ascii=False)+","+json.dumps(cls,ensure_ascii=False)+")\n"
    for cls in ["", "bg-blue-600 text-white px-4 py-2 rounded-lg", "sm:p-8 hover:bg-blue-500", "w-1/2 p-1.5 -mt-1 opacity-50", " ".join(f"c{i}" for i in range(32)), "x"*64]:
        r=test(code("root",cls),"--target","wasm");check(r.returncode==0,r)
    for cls in [" x","x ","x  y","x\ty","x\ny","x\n","x x","x; color:red","[url(http://bad)]","<script>","a\"onload","@import","url(http://x)","a💙","x\\y","x"*65," ".join(f"c{i}" for i in range(33))," ".join(chr(97+i)*64 for i in range(8))]:
        r=test(code("root",cls),"--target","wasm");check(r.returncode!=0 and "TERN-E" in r.stderr,(cls,r.stderr))
    for id in ["","../outside","x y","x\n","*","x"*65,"x💙"]:
        r=test(code(id,"valid"),"--target","wasm");check(r.returncode!=0 and "TERN-E" in r.stderr,r)
    for s in ['use std.ui\nlet c = "ok"\nui.set_classes("root", c)','use std.ui\nlet id = "root"\nui.set_classes(id, "ok")','use std.ui\nui.set_classes("root", 1)','use std.ui\nui.set_classes("root")','use std.ui\nui.set_classes("root","ok","extra")']:
        r=test(s,"--target","wasm");check(r.returncode!=0 and "TERN-E" in r.stderr,r)
    r=test(code("root","ok"));check(r.returncode!=0 and "TERN-E" in r.stderr,r)
    manifest.write_text("[permissions]\nui_dom=false\n")
    r=test(code("root","ok"),"--target","wasm");check(r.returncode!=0 and "TERN-E" in r.stderr,r)
    manifest.write_text("[permissions]\nui_dom=true\n")
    r=run([CLI,"context",source,"--target","wasm"]);check(r.returncode==0,r)
    check("ui.dom" in r.stdout)
    r=run([CLI,"build",ROOT/"examples/tailwind_counter/main.tern","--target","wasm","--profile","size","-o",p/"counter.wasm"])
    check(r.returncode==0 and (p/"counter.wasm").stat().st_size>0,r)
print(f"PASS {checks} UI class compile-time literal, token, target, authorization and actual Wasm build checks")
