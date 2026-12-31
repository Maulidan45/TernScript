#!/usr/bin/env python3
"""Actual TernScript Todo CRUD, dashboard, durable state and Wasm UI via dev."""
import json,pathlib,subprocess,tempfile
from todo_fixture import ROOT,CLI,BASE,fixture,running,request
checks=0
def check(ok,detail=None):
    global checks
    assert ok,detail
    checks+=1
def expect(port,path,value,body=None,**kwargs):
    result=request(port,path,body,**kwargs)
    check(result==(200,value),(path,result,value))
def summary(states):
    p=states.count(1);c=states.count(2)
    return {"total":p+c,"pending":p,"completed":c,"states":states}
with tempfile.TemporaryDirectory() as tmp:
    root=pathlib.Path(tmp)
    project,p,dev,store,env=fixture(root/"api")
    server=root/"server"
    subprocess.run([CLI,"build",project/"server.tern","-o",server],check=True)
    contract=json.loads((project/"ui/contracts.json").read_text())
    check([(x["method"],x["path"]) for x in contract["endpoints"]]==[("POST","/todo/{id}"),("GET","/todo/{id}"),("GET","/state/{id}"),("POST","/state/{id}"),("GET","/summary/{id}")])
    states=[0]*8
    with running([server],env,root/"api1.log","listening") as proc:
        expect(p,"/summary/0",summary(states))
        expect(p,"/todo/1","")
        expect(p,"/state/1",0)
        # Missing/invalid slot, invalid actions, empty/oversized title, schema.
        for id in [0,9,9223372036854775807]:
            path=f"/todo/{id}"
            expect(p,path,"")
            expect(p,path,"",{"text":"reject"})
            expect(p,f"/state/{id}",-1)
            expect(p,f"/state/{id}",-1,{"action":1})
        for action in [-1,0,4,9223372036854775807]:
            expect(p,"/state/1",-1,{"action":action})
        for title in ["","x"*513,"🌊"*129,"a\nb","a\rb"]:
            expect(p,"/todo/1","",{"text":title})
        for raw in [b'{"text":"a","text":"b"}',b'{"text":"a","extra":1}',b'{"text":5}',b'{}',b'{"text":"a\\u0000b"}']:
            check(request(p,"/todo/1",raw=raw)[0]==400,raw)
        for raw in [b'{"action":1.0}',b'{"action":true}',b'{"action":1,"extra":0}',b'{"action":1,"action":2}',b'{}']:
            check(request(p,"/state/1",raw=raw)[0]==400,raw)
        check(request(p,"/todo/-1")[0]==400)
        check(request(p,"/todo/01")[0]==400)
        check(request(p,"/missing/1")[0]==404)
        check(request(p,"/todo/1",method="PUT")[0]==405)
        expect(p,"/summary/1",{"total":-1,"pending":-1,"completed":-1,"states":states})
        expect(p,"/summary/0",summary(states))
        title="Unicode 🌊 <b>literal</b> O'Reilly'); DROP TABLE todos;--"
        expect(p,"/todo/1",title,{"text":title});states[0]=1
        expect(p,"/state/1",1);expect(p,"/todo/1",title)
        expect(p,"/summary/0",summary(states))
        expect(p,"/state/1",2,{"action":1});states[0]=2
        expect(p,"/state/1",2,{"action":1})
        expect(p,"/summary/0",summary(states))
        updated="Updated 🌊"
        expect(p,"/todo/1",updated,{"text":updated})
        expect(p,"/state/1",2);expect(p,"/todo/1",updated)
        # Semantic denials leave existing row untouched.
        expect(p,"/todo/1","",{"text":""});expect(p,"/state/1",-1,{"action":0})
        expect(p,"/todo/1",updated);expect(p,"/state/1",2)
        expect(p,"/state/1",1,{"action":2});states[0]=1
        expect(p,"/state/1",1,{"action":2})
        for id in range(2,9):
            task="🌊"*128 if id==8 else f"Task {id}"
            expect(p,f"/todo/{id}",task,{"text":task})
            states[id-1]=1
            if id%2==0:
                expect(p,f"/state/{id}",2,{"action":1});states[id-1]=2
        expect(p,"/summary/0",summary(states))
        for id in [2,4,7]:
            expect(p,f"/state/{id}",0,{"action":3})
            states[id-1]=0
            expect(p,f"/state/{id}",0,{"action":3})
            expect(p,f"/todo/{id}","")
            expect(p,f"/state/{id}",0,{"action":1})
        expect(p,"/summary/0",summary(states))
    check(any(store.iterdir()))
    with running([server],env,root/"api2.log","listening"):
        expect(p,"/summary/0",summary(states))
        expect(p,"/todo/1",updated)
        expect(p,"/todo/8","🌊"*128)
        expect(p,"/state/8",2)
        for id,want in enumerate(states,1):
            expect(p,f"/state/{id}",want)
        expect(p,"/state/1",0,{"action":3});states[0]=0
        expect(p,"/summary/0",summary(states))
    # Actual Wasm with simulated DOM, real strict dev proxy and native DB.
    project,p,dev,store,env=fixture(root/"ui")
    for mode in ["write","read"]:
        with running([CLI,"dev",project,"--port",str(dev)],env,root/f"ui-{mode}.log",f"http://127.0.0.1:{dev}"):
            subprocess.run(["node",ROOT/"tests/test_todo_ui.mjs",f"http://127.0.0.1:{dev}",mode],check=True,timeout=30)
            check(True)
print(f"PASS {checks} actual Todo API/CRUD/dashboard/restart and compiled Wasm UI checks")
