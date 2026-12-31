#!/usr/bin/env python3
"""Read-only discovery, no tool execution or private path disclosure."""
import json,os,pathlib,subprocess,tempfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
def run(args,env=None,success=True):
    p=subprocess.run([str(CLI),"doctor",*args],env=env,capture_output=True,text=True,timeout=10)
    assert (p.returncode==0)==success,(p.stdout,p.stderr)
    return p
def value(env=None):
    p=run(["--format","json"],env)
    assert not p.stderr,p.stderr
    return json.loads(p.stdout),p.stdout
r,text=value()
assert r["schema"]=="ternscript-doctor-v1" and r["evidence"]=="presence_only_no_execution"
assert r["capabilities"]["production_ready"] is False
assert r["platform"]["wsl_required"] is False
assert r["platform"]["os"] in ("linux","windows")
assert "Read-only presence checks" in run([]).stdout
run(["--install"],success=False)
run(["--format","yaml"],success=False)
with tempfile.TemporaryDirectory(prefix="tern-doctor-secret-path-") as tmp:
    d=pathlib.Path(tmp)
    sentinel=d/"MUST_NOT_EXECUTE"
    windows=r["platform"]["os"]=="windows"
    fake=d/("node.exe" if windows else "node")
    # It is intentionally an executable-looking local file; inventory must
    # not invoke it. On Linux invoking it would create the sentinel.
    fake.write_text("#!/bin/sh\ntouch '"+str(sentinel)+"'\n")
    fake.chmod(0o700)
    archive=d/"not-verified.a";archive.write_bytes(b"not an archive")
    e={k:v for k,v in os.environ.items() if not k.startswith("TERN_")}
    e["PATH"]=str(d)
    if windows:
        e["TERN_CLANG"]=str(fake)
        e["TERN_WIN_CORE_LIB"]=str(archive)
    else:
        e["TERN_WASM_LD"]=str(fake)
        e["TERN_TEXT_LIB"]=str(archive)
    before=sorted(x.name for x in d.iterdir())
    x,raw=value(e)
    assert x["tools"]["node"]=="present_unverified"
    if windows:
        assert x["tools"]["native_linker"]=="configured_file_unverified"
        assert x["runtime_archives"]["native_core"]=="configured_file_unverified"
        assert x["capabilities"]["native_web"]=="preview_loopback_archive_required"
        e["TERN_CLANG"]="relative.exe"
        assert value(e)[0]["tools"]["native_linker"]=="invalid_config"
    else:
        assert x["tools"]["native_linker"]=="missing"
        assert x["tools"]["wasm_linker"]=="configured_file_unverified"
        assert x["runtime_archives"]["text_list"]=="configured_file_unverified"
        e["TERN_WASM_LD"]=""
        assert value(e)[0]["tools"]["wasm_linker"]=="invalid_config"
    assert str(d) not in raw and "MUST_NOT_EXECUTE" not in raw
    assert before==sorted(x.name for x in d.iterdir()) and not sentinel.exists()
print("PASS 14 doctor read-only capability, option, no-execution and privacy checks")
