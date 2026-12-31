#!/usr/bin/env python3
"""Actual native coroutine interleaving, bounded FIFO and deadline cancellation."""
import os,pathlib,subprocess,tempfile,time
ROOT=pathlib.Path(__file__).resolve().parents[1];CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
def run(src,profile="release"):
    with tempfile.TemporaryDirectory() as d:
        p=pathlib.Path(d);file=p/"main.tern";file.write_text("use std.task\n"+src)
        (p/"ternscript.toml").write_text("[permissions]\ntask_schedule=true\n")
        exe=p/"app"
        subprocess.run([CLI,"build",file,"--profile",profile,"-o",exe],stdout=subprocess.DEVNULL,check=True)
        start=time.monotonic()
        out=subprocess.run([exe],capture_output=True,text=True,timeout=4)
        assert out.returncode==0,out
        return out.stdout,out.stderr,time.monotonic()-start
for profile in ("debug","release","size"):
    out,err,t=run('async fn a(){var x=10\nprint("A start")\nawait task.sleep(80)\nx+=1\nprint(x)}\nasync fn b(){print("B start")\nawait task.sleep(10)\nprint("B done")}\nprint(task.run(a,b))',profile)
    assert out=="A start\nB start\nB done\n11\n0\n",out
    out,err,t=run('async fn a(){var x=0\nawait task.sleep(0)\nx+=1\nprint(x)}\nprint(task.run(a,a))',profile)
    assert out=="1\n1\n0\n",out
    out,err,t=run('async fn a(){print("start")\nawait task.sleep(500)\nprint("must not run")}\nprint(task.run_for(20,a))',profile)
    assert out=="start\n75\n" and "TERN-R0403" in err,(out,err)
    out,err,t=run('async fn a(){await task.sleep(-1)}\nprint(task.run(a))',profile)
    assert out=="64\n" and "TERN-R0405" in err
    out,err,t=run('async fn a(){let x=await task.recv(1)\nprint(x)}\nprint(task.run(a))',profile)
    assert out=="76\n" and "TERN-R0407" in err
    out,err,t=run('async fn a(){await task.send(16,1)}\nprint(task.run(a))',profile)
    assert out=="64\n" and "TERN-R0406" in err
    sends="\n".join(f"await task.send(0,{i})" for i in range(1,11))
    recvs="\n".join(f"let x{i}=await task.recv(0)\nprint(x{i})" for i in range(1,11))
    src=f'async fn producer(){{{sends}\nprint("producer complete")}}\nasync fn consumer(){{await task.sleep(20)\nprint("consumer ready")\n{recvs}}}\nprint(task.run(producer,consumer))'
    out,err,t=run(src,profile)
    lines=out.splitlines();assert [int(x) for x in lines if x.isdigit()]==list(range(1,11))+[0],out
    assert lines.index("consumer ready")<lines.index("producer complete"),out
    out,err,t=run('async fn a(){let x=await task.recv(0)\nprint(x)}\nasync fn b(){await task.sleep(2)\nawait task.send(0,-42)}\nprint(task.run(a,b))',profile)
    assert out=="-42\n0\n",out
    print(f"{profile}: interleaving, independent frames, deadline, invalid timer, deadlock, channel bounds, FIFO/backpressure and receiver rendezvous PASS")
print("24 structured task runtime cases passed.")
