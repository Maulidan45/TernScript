#!/usr/bin/env python3
"""Real JSON-RPC stdio client, unsaved edits, completion, hover, format and symbols."""
import os
import json,pathlib,subprocess,tempfile,select,time
ROOT=pathlib.Path(__file__).resolve().parents[1];CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
with tempfile.TemporaryDirectory() as d:
    root=pathlib.Path(d);file=root/"main.tern"
    source='use std.math\nfn add(a:Int,b:Int)->Int=a+b\nlet answer=add(2,3)\nprint(answer)\n'
    file.write_text(source)
    proc=subprocess.Popen([CLI,"lsp"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    def send(method,params=None,id=None):
        msg={"jsonrpc":"2.0","method":method}
        if params is not None:msg["params"]=params
        if id is not None:msg["id"]=id
        b=json.dumps(msg).encode();proc.stdin.write(f"Content-Length: {len(b)}\r\n\r\n".encode()+b);proc.stdin.flush()
    def recv():
        assert select.select([proc.stdout],[],[],5)[0],"LSP timed out"
        headers={}
        while True:
            line=proc.stdout.readline()
            assert line,proc.stderr.read().decode()
            if line==b"\r\n":break
            k,v=line.decode().split(":",1);headers[k.lower()]=v.strip()
        return json.loads(proc.stdout.read(int(headers["content-length"])))
    uri=file.as_uri();send("initialize",{"rootUri":root.as_uri(),"capabilities":{}},1);r=recv();assert r["result"]["capabilities"]["hoverProvider"]
    send("initialized",{})
    send("textDocument/didOpen",{"textDocument":{"uri":uri,"languageId":"ternscript","version":1,"text":source}})
    r=recv();assert r["method"]=="textDocument/publishDiagnostics" and r["params"]["diagnostics"]==[],r
    send("textDocument/hover",{"textDocument":{"uri":uri},"position":{"line":3,"character":8}},2)
    r=recv();assert r["result"]["contents"]["value"]=="Int",r
    send("textDocument/completion",{"textDocument":{"uri":uri},"position":{"line":2,"character":0}},3)
    r=recv();labels={x["label"] for x in r["result"]["items"]};assert {"add","math.sqrt","fn","print"}<=labels,labels
    send("textDocument/documentSymbol",{"textDocument":{"uri":uri}},4);r=recv();assert any(x["name"]=="add" for x in r["result"])
    send("textDocument/formatting",{"textDocument":{"uri":uri},"options":{"tabSize":4,"insertSpaces":True}},5);r=recv();assert "fn add(a: Int, b: Int) -> Int" in r["result"][0]["newText"],r
    incomplete="use std.math\nmath."
    send("textDocument/didChange",{"textDocument":{"uri":uri,"version":2},"contentChanges":[{"text":incomplete}]})
    r=recv();assert r["params"]["diagnostics"],r
    send("textDocument/completion",{"textDocument":{"uri":uri},"position":{"line":1,"character":5}},6)
    r=recv();assert "sqrt" in {x["label"] for x in r["result"]["items"]},r
    invalid='let x:Int="wrong"\n'
    send("textDocument/didChange",{"textDocument":{"uri":uri,"version":3},"contentChanges":[{"text":invalid}]})
    r=recv();assert r["params"]["diagnostics"][0]["code"]=="TERN-E0201",r
    send("textDocument/didChange",{"textDocument":{"uri":uri,"version":4},"contentChanges":[{"text":source}]})
    assert recv()["params"]["diagnostics"]==[]
    # New native std.fs capability is discoverable but requires root grant.
    file_text='use std.fs\nlet t=fs.read_text("input.txt")\n'
    send("textDocument/didChange",{"textDocument":{"uri":uri,"version":5},"contentChanges":[{"text":file_text}]})
    r=recv();assert r["params"]["diagnostics"][0]["code"]=="TERN-E0403",r
    (root/"ternscript.toml").write_text('[permissions]\nfilesystem_read=["input.txt"]\nui_dom=true\n')
    send("textDocument/didChange",{"textDocument":{"uri":uri,"version":6},"contentChanges":[{"text":file_text}]})
    assert recv()["params"]["diagnostics"]==[]
    send("textDocument/completion",{"textDocument":{"uri":uri},"position":{"line":1,"character":9}},8)
    r=recv();labels={x["label"].removeprefix("fs.") for x in r["result"]["items"]};assert {"read_text","read_int_for"}<=labels,r
    # Text is genuinely supported on Wasm. FS remains native-only.
    ui_text='use std.ui\nuse std.text\nlet t=text.new("hi")\nui.set_text_owned("out",t)\n'
    send("textDocument/didChange",{"textDocument":{"uri":uri,"version":7},"contentChanges":[{"text":ui_text}]})
    r=recv();assert r["params"]["diagnostics"]==[],r
    mixed='use std.fs\nuse std.ui\nlet t=fs.read_text("input.txt")\nui.set_text_owned("out",t)\n'
    send("textDocument/didChange",{"textDocument":{"uri":uri,"version":8},"contentChanges":[{"text":mixed}]})
    r=recv();assert r["params"]["diagnostics"][0]["code"]=="TERN-E0402",r
    cli_text='use std.io\nlet t=io.arg(0)\n'
    send("textDocument/didChange",{"textDocument":{"uri":uri,"version":9},"contentChanges":[{"text":cli_text}]})
    r=recv();assert r["params"]["diagnostics"][0]["code"]=="TERN-E0403",r
    (root/"ternscript.toml").write_text('[permissions]\nprocess_args=true\nstdin_read=true\nui_dom=true\n')
    send("textDocument/didChange",{"textDocument":{"uri":uri,"version":10},"contentChanges":[{"text":cli_text}]})
    assert recv()["params"]["diagnostics"]==[]
    send("textDocument/completion",{"textDocument":{"uri":uri},"position":{"line":1,"character":9}},9)
    r=recv();labels={x["label"] for x in r["result"]["items"]};assert "arg_count" in labels or "io.arg_count" in labels,r
    mixed_io='use std.io\nuse std.ui\nlet t=io.read_stdin()\nui.set_text_owned("out",t)\n'
    send("textDocument/didChange",{"textDocument":{"uri":uri,"version":11},"contentChanges":[{"text":mixed_io}]})
    r=recv();assert r["params"]["diagnostics"][0]["code"]=="TERN-E0402",r
    json_text='use std.json\nuse std.text\nlet t=text.new("null")\nprint(json.valid(t))\n'
    send("textDocument/didChange",{"textDocument":{"uri":uri,"version":12},"contentChanges":[{"text":json_text}]})
    assert recv()["params"]["diagnostics"]==[]
    send("textDocument/completion",{"textDocument":{"uri":uri},"position":{"line":3,"character":11}},10)
    r=recv();labels={x["label"] for x in r["result"]["items"]};assert "get_float" in labels or "json.get_float" in labels,r
    mixed_json='use std.json\nuse std.text\nuse std.ui\nlet t=text.new("null")\nlet q=json.quote(t)\nui.set_text_owned("out",q)\n'
    send("textDocument/didChange",{"textDocument":{"uri":uri,"version":13},"contentChanges":[{"text":mixed_json}]})
    r=recv();assert r["params"]["diagnostics"]==[],r
    conversion_text='use std.text\nlet t=text.from_int(7)\nlet parsed=text.parse_int(t)\n'
    send("textDocument/didChange",{"textDocument":{"uri":uri,"version":14},"contentChanges":[{"text":conversion_text}]})
    assert recv()["params"]["diagnostics"]==[]
    send("textDocument/completion",{"textDocument":{"uri":uri},"position":{"line":1,"character":11}},11)
    r=recv();labels={x["label"].removeprefix("text.") for x in r["result"]["items"]}
    assert {"from_int","from_bool","parse_int","parse_bool","trim"}<=labels,r
    class_text='use std.ui\nui.set_classes("root","bg-blue-600 text-white")\n'
    send("textDocument/didChange",{"textDocument":{"uri":uri,"version":15},"contentChanges":[{"text":class_text}]})
    assert recv()["params"]["diagnostics"]==[]
    send("textDocument/completion",{"textDocument":{"uri":uri},"position":{"line":1,"character":3}},12)
    r=recv();labels={x["label"].removeprefix("ui.") for x in r["result"]["items"]};assert "set_classes" in labels,r
    task_text='use std.task\nasync fn w(n:Int){print(n)}\nprint(task.run_int(w,7))\n'
    send("textDocument/didChange",{"textDocument":{"uri":uri,"version":16},"contentChanges":[{"text":task_text}]})
    r=recv();assert r["params"]["diagnostics"][0]["code"]=="TERN-E0403",r
    (root/"ternscript.toml").write_text('[permissions]\ntask_schedule=true\n')
    send("textDocument/didChange",{"textDocument":{"uri":uri,"version":17},"contentChanges":[{"text":task_text}]})
    assert recv()["params"]["diagnostics"]==[]
    send("textDocument/completion",{"textDocument":{"uri":uri},"position":{"line":2,"character":11}},13)
    r=recv();labels={x["label"].removeprefix("task.") for x in r["result"]["items"]}
    assert {"run","run_for","run_int","run_for_int","recv_for","send_for"}<=labels,r
    scoped_text='use std.http\nfn show(user:Int,id:Int)->Int=user\nprint(http.serve_routes_tls_users(8140,1,"GET","/identity",show))\n'
    send("textDocument/didChange",{"textDocument":{"uri":uri,"version":18},"contentChanges":[{"text":scoped_text}]})
    r=recv();assert r["params"]["diagnostics"][0]["code"]=="TERN-E0403",r
    (root/"ternscript.toml").write_text('[permissions]\nnetwork_bearer=true\nnetwork_tls=true\nnetwork_users=true\nnetwork_listen=["127.0.0.1:8140"]\n')
    send("textDocument/didChange",{"textDocument":{"uri":uri,"version":19},"contentChanges":[{"text":scoped_text}]})
    assert recv()["params"]["diagnostics"]==[]
    send("textDocument/completion",{"textDocument":{"uri":uri},"position":{"line":2,"character":11}},14)
    r=recv();labels={x["label"].removeprefix("http.") for x in r["result"]["items"]}
    assert "serve_routes_tls_users" in labels,r
    assert file.read_text()==source,"LSP must not write unsaved changes"
    send("textDocument/didClose",{"textDocument":{"uri":uri}});assert recv()["params"]["diagnostics"]==[]
    send("shutdown",None,7);assert recv()["result"] is None
    send("exit");proc.wait(timeout=3);assert proc.returncode==0
print("LSP JSON-RPC PASS: initialize/open diagnostics, typed hover, module completion, document symbols, token-safe formatting, incomplete edit completion, unsaved type error recovery, native file/CLI grants, JSON and Text conversion completion, Wasm Text/JSON vs mixed native capabilities, class, scoped users and contextual task completion, close/shutdown.")
# Additional unit-level UTF-16 spans are exercised by compiler's source spans tests;
# LSP's current implementation returns first diagnostic only and never writes editor text.
