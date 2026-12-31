#!/usr/bin/env python3
"""Actual native static rendering, schema, bounded child, escaped output and refusal tests."""
import copy,hashlib,html,json,os,pathlib,stat,subprocess,tempfile,time
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
base={k:v for k,v in os.environ.items() if not k.startswith("TERN_")}
checks=0
def check(ok,detail=None):
    global checks
    assert ok,detail
    checks+=1
def snapshot(p):
    return {str(f.relative_to(p)):hashlib.sha256(f.read_bytes()).hexdigest() for f in p.rglob("*") if f.is_file() and not f.is_symlink()}
with tempfile.TemporaryDirectory() as tmp:
    root=pathlib.Path(tmp);src=root/"main.tern";manifest=root/"ternscript.toml"
    def call(*args,ok=True,env=base,timeout=30):
        r=subprocess.run([CLI,*args],cwd=root,env=env,stdin=subprocess.DEVNULL,capture_output=True,timeout=timeout)
        check((r.returncode==0)==ok,(args,r.returncode,r.stdout,r.stderr))
        return r
    example=ROOT/"examples/static_site/main.tern"
    a=root/"out-a";b=root/"out-b"
    r=call("ssg",example,"-o",a)
    check(b"Generated 2 static pages" in r.stdout)
    call("ssg",example,"--profile","size","--output",b)
    check(snapshot(a)==snapshot(b) and set(snapshot(a))=={"index.html","about.html","style.css"})
    check(stat.S_IMODE(a.stat().st_mode)==0o700 and all(stat.S_IMODE(p.stat().st_mode)==0o600 for p in a.iterdir()))
    index=(a/"index.html").read_text();about=(a/"about.html").read_text()
    check("Build native, render static 🌊" in index)
    check("&lt;img src=x onerror=alert(1)&gt; &amp; O&#39;Reilly" in index)
    check("<img" not in index and "<script" not in index and "javascript:" not in index)
    check('<a href="index.html" aria-current="page">Home</a>' in index and '<a href="about.html">About</a>' in index)
    check('<a href="about.html" aria-current="page">About</a>' in about)
    check("default-src 'none'; style-src 'self'; base-uri 'none'; form-action 'none'" in index)
    check('href="style.css"' in index and 'name="viewport"' in index)
    initial=snapshot(a)
    call("ssg",example,"-o",a,ok=False);check(snapshot(a)==initial)
    bad=root/"no-output"
    invalidflags=[
        ["ssg",example],
        ["ssg","-o",bad],
        ["ssg",example,"--target","wasm","-o",bad],
        ["ssg",example,"--format","json","-o",bad],
        ["ssg",example,"--managed","-o",bad],
        ["ssg",example,"-o",bad,"-o",root/"other"],
        ["ssg",example,"--profile","nonsense","-o",bad],
    ]
    for args in invalidflags:
        call(*args,ok=False);check(not bad.exists() and not (root/"other").exists())
    call("ssg",example,"-o",example,ok=False)
    data=root/"userfile";data.write_bytes(b"untouched")
    call("ssg",example,"-o",data,ok=False);check(data.read_bytes()==b"untouched")
    link=root/"link";link.symlink_to(a,target_is_directory=True)
    call("ssg",example,"-o",link,ok=False);check(link.is_symlink() and snapshot(a)==initial)
    dangling=root/"dangling";dangling.symlink_to(bad)
    call("ssg",example,"-o",dangling,ok=False);check(dangling.is_symlink() and not bad.exists())
    call("ssg",example,"-o",root/"missing"/"out",ok=False);check(not (root/"missing").exists())
    call("ssg",example,"-o",".",ok=False)
    def source_for(raw):
        # Use Text literal, not interpolating print string. JSON string escaping
        # also encodes the embedded JSON's backslashes and quotes literally.
        src.write_text("use std.text\nlet t=text.new("+json.dumps(raw,ensure_ascii=False)+")\ntext.print(t)\n")
    valid={"pages":[{"slug":"index","title":"<Title> \"quoted\" & 'name'","heading":"Hello 🌊 </h1><script>bad</script>","paragraphs":["<a href='javascript:no'>link</a>","Tabs\tand newline\n","こんにちは"]},{"slug":"a-2","title":"Second","heading":"Another","paragraphs":["literal"]}]}
    source_for(json.dumps(valid,ensure_ascii=False))
    custom=root/"custom"
    call("ssg",src,"-o",custom)
    rendered=(custom/"index.html").read_text()
    check("<title>"+html.escape(valid["pages"][0]["title"],quote=True).replace("&#x27;","&#39;")+"</title>" in rendered)
    check("&lt;/h1&gt;&lt;script&gt;bad&lt;/script&gt;" in rendered and "<script>" not in rendered)
    check("&lt;a href=&#39;javascript:no&#39;&gt;link&lt;/a&gt;" in rendered and '<a href="javascript:' not in rendered)
    check("Tabs\tand newline\n" in rendered and "こんにちは" in rendered and (custom/"a-2.html").is_file())
    # Stable input-independent page order/nav, exact output for reordered list.
    flip=copy.deepcopy(valid);flip["pages"].reverse()
    source_for(json.dumps(flip,ensure_ascii=False)); reverse=root/"reverse"
    call("ssg",src,"-o",reverse);check(snapshot(custom)==snapshot(reverse))
    raw_invalid=["","{}","[]",'{"pages":[]}',"not JSON",'{"pages":[]}{}','{"pages":[],"pages":[]}', '{"pages":[{"slug":"index","slug":"index","title":"a","heading":"b","paragraphs":["c"]}]}']
    for raw in raw_invalid:
        source_for(raw);call("ssg",src,"-o",bad,ok=False);check(not bad.exists())
    variants=[]
    def variant(change):
        v=copy.deepcopy(valid);change(v);variants.append(v)
    variant(lambda v:v.update(extra=False))
    variant(lambda v:v["pages"][0].update(extra=False))
    variant(lambda v:v["pages"][0].pop("heading"))
    variant(lambda v:v["pages"][0].update(slug="../secret"))
    variant(lambda v:v["pages"][0].update(slug="/index"))
    variant(lambda v:v["pages"][0].update(slug="Index"))
    variant(lambda v:v["pages"][0].update(slug="index.html"))
    variant(lambda v:v["pages"][0].update(slug="a"*49))
    variant(lambda v:v["pages"][0].update(slug="-index"))
    variant(lambda v:v["pages"][0].update(slug="a/b"))
    variant(lambda v:v["pages"][0].update(slug="a_1"))
    variant(lambda v:v["pages"][0].update(slug="a%2f"))
    variant(lambda v:v["pages"][0].update(slug=""))
    variant(lambda v:v["pages"][0].update(slug="other"))
    variant(lambda v:v["pages"][0].update(slug="a-2"))
    variant(lambda v:v["pages"][0].update(title="a"*129))
    variant(lambda v:v["pages"][0].update(title="🌊"*33))
    variant(lambda v:v["pages"][0].update(title=""))
    variant(lambda v:v["pages"][0].update(heading="x"*257))
    variant(lambda v:v["pages"][0].update(heading=None))
    variant(lambda v:v["pages"][0].update(paragraphs=[]))
    variant(lambda v:v["pages"][0].update(paragraphs=["x"]*17))
    variant(lambda v:v["pages"][0].update(paragraphs=["x"*4097]))
    variant(lambda v:v["pages"][0].update(paragraphs=[{"text":"no"}]))
    variant(lambda v:v["pages"][0].update(paragraphs=["bad\0value"]))
    variant(lambda v:v["pages"][0].update(paragraphs=["bad\u001fvalue"]))
    variant(lambda v:v["pages"][0].update(paragraphs="not array"))
    variant(lambda v:v.update(pages=[dict(v["pages"][0],slug="p"+str(i)) for i in range(17)]))
    for v in variants:
        source_for(json.dumps(v,ensure_ascii=False))
        call("ssg",src,"-o",bad,ok=False);check(not bad.exists())
    # Bounded output, renderer failure and deterministic wall-time supervision.
    src.write_text('use std.text\nvar t=text.new("x")\nfor i in 0..17 {text.append_text(t,t)}\ntext.print(t)\n')
    r=call("ssg",src,"-o",bad,ok=False);check(b"output exceeds 64 KiB" in r.stderr and not bad.exists(),r.stderr)
    src.write_text("assert(false)\n")
    r=call("ssg",src,"-o",bad,ok=False);check(b"renderer failed" in r.stderr and not bad.exists(),r.stderr)
    src.write_text("while true {}\n")
    start=time.monotonic();r=call("ssg",src,"-o",bad,ok=False,timeout=22)
    check(b"renderer timed out" in r.stderr and 9.5<=time.monotonic()-start<21 and not bad.exists(),r.stderr)
    # A valid document printed before a render failure still produces no site.
    source_for(json.dumps(valid,ensure_ascii=False));src.write_text(src.read_text()+"assert(false)\n")
    call("ssg",src,"-o",bad,ok=False);check(not bad.exists())
    # Existing capability grants cannot turn SSG into DB/network/IO/task/UI.
    cases=[
        ('use std.http\nprint(http.serve(8091,"hi",1))','network_listen=["127.0.0.1:8091"]'),
        ('use std.db\nprint(db.query("SELECT 1"))','database_memory=true'),
        ('use std.io\nprint(io.arg_count())','process_args=true'),
        ('use std.io\nuse std.text\nlet s=io.read_stdin()\ntext.print(s)','stdin_read=true'),
        ('use std.fs\nuse std.text\nlet t=fs.read_text("input.txt")\ntext.print(t)','filesystem_read=["input.txt"]'),
        ((ROOT/"examples/async/main.tern").read_text(),'task_schedule=true'),
    ]
    for code,grant in cases:
        src.write_text(code);manifest.write_text("[permissions]\n"+grant+"\n")
        call("check",src)
        r=call("ssg",src,"-o",bad,ok=False,env={**base,"TERN_ALLOW_LISTEN":"127.0.0.1:8091","TERN_ALLOW_DB":"memory","TERN_ALLOW_ARGS":"1","TERN_ALLOW_STDIN":"1","TERN_ALLOW_FS_READ":"input.txt","TERN_FS_READ_DIR":str(root),"TERN_ALLOW_TASKS":"1"})
        check(b"ssg requires a native renderer" in r.stderr and not bad.exists(),r.stderr)
    manifest.unlink()
    check(data.read_bytes()==b"untouched" and snapshot(a)==initial)
print(f"PASS {checks} native static generation, HTML escaping, effect denial and bounded renderer checks")
