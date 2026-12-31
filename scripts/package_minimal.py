#!/usr/bin/env python3
"""Local selective developer ZIP with no system libraries or Rust toolchain."""
import argparse,hashlib,json,os,pathlib,re,stat,subprocess,zipfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
DIST=ROOT/"dist"
PROFILES={"core":(),"task":("libtern_task.a",),"sqlite":("libtern_db.a",),"redis":("libtern_redis.a",),"mariadb":("libtern_mariadb.a",),"mongodb":("libtern_mongodb.a",),"firestore":("libtern_firestore.a",),"firestore-web":("libtern_firestore_web.a",),
          "hydration":("libtern_full.a",),"fullstack":("libtern_full.a",),"users":("libtern_full.a",),
          "web":("libtern_http.a","libtern_db.a","libtern_full.a","libtern_task.a","libtern_text.a")}
PROFILES["all"]=tuple(f"libtern_{s}.a" for s in ("http","db","full","task","text","redis","mariadb","mongodb","firestore","firestore_web"))
parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument("profile",choices=PROFILES)
parser.add_argument("output",type=pathlib.Path)
parser.add_argument("--runtime-variant",choices=("release","compact","pooled","pooled-compact"),default="release")
parser.add_argument("--rust-license-dir",type=pathlib.Path,required=True)
args=parser.parse_args()
out=args.output.resolve()
assert not out.is_relative_to(ROOT) and not out.exists(),"choose a new output outside source"
expected={line.split("  ",1)[1]:line.split("  ",1)[0] for line in (DIST/"SHA256SUMS").read_text().splitlines()}
version=subprocess.check_output([DIST/"ternscript-linux-x86_64","--version"],text=True).strip()
files={}
def add(name,path,mode=0o644):
    assert name not in files and path.is_file() and not path.is_symlink(),name
    files[name]=(path.read_bytes(),mode)
compiler=DIST/"ternscript-linux-x86_64"
assert hashlib.sha256(compiler.read_bytes()).hexdigest()==expected[compiler.name]
add("ternscript",compiler,0o755)
variant=args.runtime_variant
assert variant=="release" or PROFILES[args.profile],"core has no optional runtime"
assert not variant.startswith("pooled") or args.profile=="all","shared runtime pool is intended for the all-runtime profile"
def digest(p):return hashlib.sha256(p.read_bytes()).hexdigest()
if variant.startswith("pooled"):
    pool=ROOT/("target/runtime-pool-compact" if variant=="pooled-compact" else "target/runtime-pool-release")
    original=expected if variant=="pooled" else {line.split("  ",1)[1]:line.split("  ",1)[0] for line in (ROOT/"docs/compact-runtime-SHA256SUMS").read_text().splitlines()}
    meta=json.loads((pool/"runtime-pool.json").read_text())
    assert set(meta["archives"])==set(PROFILES["all"])
    for name in PROFILES["all"]:
        a=meta["archives"][name]
        assert a["original_sha256"]==original[name]
        path=pool/name
        assert digest(path)==a["thin_sha256"] and path.open("rb").read(8)==b"!<thin>\n"
        add(name,path)
    assert set(meta["objects"])=={x["object"] for a in meta["archives"].values() for x in a["members"]}
    for name,entry in sorted(meta["objects"].items()):
        assert re.fullmatch(r"objects/[0-9a-f]{64}\.o",name)
        path=pool/name
        assert digest(path)==entry["sha256"] and path.stat().st_size==entry["bytes"]
        add(name,path)
    add("runtime-pool.json",pool/"runtime-pool.json")
else:
    directory=DIST
    digests=expected
    if variant=="compact":
        directory=ROOT/"target/compact"
        digests={line.split("  ",1)[1]:line.split("  ",1)[0] for line in (ROOT/"docs/compact-runtime-SHA256SUMS").read_text().splitlines()}
    for name in PROFILES[args.profile]:
        path=directory/name
        assert digest(path)==digests[name]
        add(name,path)
profile={"version":version,"profile":args.profile,"runtime_variant":variant,"runtime_archives":list(PROFILES[args.profile]),"target":"linux-x86_64","system_requirements":"Linux x86_64 + system LLVM19, compatible C linker; pooled requires GNU-compatible thin archive support"}
if commit:=os.environ.get("GITHUB_SHA"):
    assert re.fullmatch(r"[0-9a-f]{40}",commit),"invalid CI source commit"
    profile["source_commit"]=commit
files["PROFILE.json"]=(json.dumps(profile,indent=2).encode()+b"\n",0o644)
add("LICENSE",ROOT/"LICENSE")
add("install-local.py",ROOT/"scripts/install_local.py")
add("sbom.cdx.json",ROOT/"docs/sbom.cdx.json")
# Include the small self-contained learning frontend in the core/web profiles.
# The precompiled stylesheet avoids requiring an additional ~109 MB CSS build
# tool just to try the example; developers can edit and regenerate separately.
if args.profile in ("core","web","all"):
    demo=ROOT/"examples/tailwind_counter"
    for name in ("main.tern","ternscript.toml","index.html","style.css","input.css","app.mjs","tern-host.mjs","TAILWIND-LICENSE.txt","README.md"):
        add("examples/tailwind_counter/"+name,demo/name)

if args.profile in ("core","web","all"):
    add("examples/nested_types/main.tern",ROOT/"examples/nested_types/main.tern")
if args.profile in ("task","all"):
    for name in ("main.tern","ternscript.toml","README.md"):
        add("examples/context_tasks/"+name,ROOT/"examples/context_tasks"/name)
if args.profile in ("users","all"):
    for name in ("main.tern","ternscript.toml","README.md","client.py","contracts.json"):
        add("examples/scoped_users/"+name,ROOT/"examples/scoped_users"/name)
if args.profile in ("fullstack","all"):
    for name in ("server.tern","ternscript.toml","README.md","ui/main.tern","ui/ternscript.toml","ui/contracts.json","ui/index.html","ui/style.css","ui/app.mjs"):
        add("examples/todo/"+name,ROOT/"examples/todo"/name)
if args.profile in ("hydration","all"):
    for name in ("server.tern","ternscript.toml","README.md","ui/main.tern","ui/ternscript.toml","ui/contracts.json","ui/index.html","ui/style.css","ui/app.mjs"):
        add("examples/hydrated/"+name,ROOT/"examples/hydrated"/name)
if args.profile in ("firestore-web","all"):
    for name in ("main.tern","ternscript.toml","README.md"):
        add("examples/firestore_api/"+name,ROOT/"examples/firestore_api"/name)
for path in sorted((ROOT/"vendor").rglob("*")):
    if path.is_file() and (re.match(r"(?i)^(license|licence|copying|copyright|notice|unlicense)([-_.].*)?$",path.name) or any(x.lower() in ("licenses","licences") for x in path.relative_to(ROOT/"vendor").parts[:-1])):
        add("licenses/"+path.relative_to(ROOT/"vendor").as_posix(),path)
# Rust 1.89 uses SPDX-named texts and a standard-library copyright report.
# Older toolchains supplied root LICENSE-APACHE/MIT. Preserve both supported
# layouts without substituting unrelated license files.
rust_licenses=args.rust_license_dir/"licenses"
if rust_licenses.is_dir():
    for required in ("Apache-2.0.txt","MIT.txt"):
        assert (rust_licenses/required).is_file(),required
    for path in sorted(rust_licenses.glob("*.txt")):
        add("licenses/rust/licenses/"+path.name,path)
    add("licenses/rust/COPYRIGHT-library.html",args.rust_license_dir/"COPYRIGHT-library.html")
else:
    for name in ["LICENSE-APACHE","LICENSE-MIT"]:
        add("licenses/rust/"+name,args.rust_license_dir/name)
info=f"""{version} | {args.profile} ({variant} runtime) Linux x86-64 prebuilt developer profile
Scoped developer profile. Requires system libLLVM.so.19.1, glibc and compatible C
compiler/linker; for WebAssembly, system wasm-ld (set TERN_WASM_LD). Rust and
Cargo not required for normal application builds. No system library or
database server bundled. Optional archives only for the chosen profile:
{', '.join(PROFILES[args.profile]) or 'none (pure core)'}.
Use ./ternscript --version and ./ternscript build project/main.tern.
Pooled: keep all .a files and the objects/ folder together after extracting;
GNU-compatible thin archive linker required. No duplicate object copies.
Compact: size-optimized native runtime archives, ordinary build syntax;
release variant remains the speed-oriented alternative.
Core/web include the small Tailwind counter source, host and precompiled CSS, plus nested copyable type example.
Use the full source checkpoint for all optional runtimes, more examples, tests,
licensed vendored sources and detailed documentation.
For verified local install use the separate trusted install-local.py, a
trusted SHA256 of this complete archive, and a private mode-0700 root.
Keep all notice/license files when redistributing these binaries. The SBOM
covers the whole Cargo workspace, not exactly this selected binary closure.
"""
files["README.txt"]=(info.encode(),0o644)
files["SHA256SUMS"]=(("\n".join(f"{hashlib.sha256(data).hexdigest()}  {name}" for name,(data,_) in sorted(files.items()))+"\n").encode(),0o644)
with zipfile.ZipFile(out,"x",zipfile.ZIP_DEFLATED,compresslevel=9) as z:
    for name,(data,mode) in sorted(files.items()):
        i=zipfile.ZipInfo(name,date_time=(2026,1,1,0,0,0))
        i.create_system=3;i.external_attr=(stat.S_IFREG|mode)<<16
        i.compress_type=zipfile.ZIP_DEFLATED
        z.writestr(i,data,compresslevel=9)
with zipfile.ZipFile(out) as z:
    assert z.testzip() is None
    assert set(z.namelist())==set(files)
    for name,(data,mode) in files.items():
        assert z.read(name)==data and (z.getinfo(name).external_attr>>16)&0o777==mode
print(f"{args.profile}/{variant}: {out.stat().st_size} compressed bytes, {sum(len(x[0]) for x in files.values())} expanded bytes, {len(files)} files; SHA256 {hashlib.sha256(out.read_bytes()).hexdigest()}")
