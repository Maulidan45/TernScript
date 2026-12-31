#!/usr/bin/env python3
"""Measure synthetic route and UI panel scaling, not a general large-project benchmark."""
import http.client,json,os,pathlib,socket,subprocess,tempfile,time
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
report=[]
for n in (1,4,16):
    with tempfile.TemporaryDirectory(prefix="tern-scale.") as d:
        root=pathlib.Path(d);native=root/"native";native.mkdir();ui=root/"ui";ui.mkdir()
        with socket.socket() as s:s.bind(("127.0.0.1",0));port=s.getsockname()[1]
        functions=[f"fn route{i}(id:Int)->Int = id + {i}" for i in range(n)]
        routes=",".join(f'"GET","/route{i}",route{i}' for i in range(n))
        src="use std.http\n"+"\n".join(functions)+f'\nprint(http.serve_routes({port},100,{routes}))\n'
        (native/"main.tern").write_text(src)
        (native/"ternscript.toml").write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{port}"]\n')
        out=root/"server"
        subprocess.run([CLI,"build",native/"main.tern","--profile","size","-o",out],check=True,capture_output=True)
        proc=subprocess.Popen([out],env=os.environ|{"TERN_ALLOW_LISTEN":f"127.0.0.1:{port}"},stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        try:
            deadline=time.monotonic()+5
            while True:
                try:
                    with socket.create_connection(("127.0.0.1",port),timeout=.1):break
                except OSError:
                    if time.monotonic()>=deadline:raise
                    time.sleep(.05)
            for i in range(n):
                with_conn=http.client.HTTPConnection("127.0.0.1",port,timeout=3)
                try:
                    with_conn.request("GET",f"/route{i}/42")
                    r=with_conn.getresponse()
                    assert r.status==200 and json.loads(r.read())==42+i
                finally:with_conn.close()
        finally:
            proc.terminate()
            try:proc.wait(timeout=3)
            except subprocess.TimeoutExpired:proc.kill();proc.wait()
        funcs=[f'fn inc{i}() {{ ui.set_state("state{i}",ui.read_state("state{i}")+1) }}' for i in range(n)]
        body=[]
        for i in range(n):
            body += [f'ui.create("root","output","output{i}","")',f'ui.create("root","button","btn{i}","+")',
                     f'ui.state_int("state{i}",0)',f'ui.bind_int("output{i}","state{i}")',f'ui.on_click("btn{i}",inc{i})']
        ui_src="use std.ui\n"+"\n".join(funcs+body)+"\n"
        (ui/"main.tern").write_text(ui_src);(ui/"ternscript.toml").write_text("[permissions]\nui_dom=true\n")
        wasm=root/"ui.wasm"
        subprocess.run([CLI,"build",ui/"main.tern","--target","wasm","--profile","size","-o",wasm],check=True,capture_output=True)
        report.append({"routes_and_panels":n,"native_source_bytes":len(src.encode()),"native_binary_bytes":out.stat().st_size,"live_routes_verified":n,"ui_source_bytes":len(ui_src.encode()),"ui_wasm_bytes":wasm.stat().st_size})
print(json.dumps({"reference":report,"limits":"Synthetic scalar typed routes tested through loopback HTTP; compiled UI panel sizes only (no new browser interaction test for panels). No database/data/layout/media or production-scale claim."},indent=2))
