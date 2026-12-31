#!/usr/bin/env python3
"""Byte-level size budget report; no downloads, no claims of actual network transfer."""
import gzip,json,os,pathlib,re,subprocess,tomllib
ROOT=pathlib.Path(__file__).resolve().parents[1]
dist=ROOT/"dist"
def bytesize(path):
    return path.stat().st_size
def closure(path):
    out=subprocess.check_output(["ldd",path],text=True)
    paths=set()
    for line in out.splitlines():
        for part in re.findall(r"(?<!\S)/[^\s]+",line):
            p=pathlib.Path(part)
            if p.is_file():paths.add(p.resolve())
    return {"unique_system_libraries":len(paths),"system_library_bytes":sum(bytesize(p) for p in paths),
            "libpq_linked":any("libpq" in p.name for p in paths)}
def frontend(name,wasm):
    folder=ROOT/"examples"/name/"ui"
    files=[folder/x for x in ("index.html","style.css","app.mjs","contracts.json")]
    files += [ROOT/"targets/wasm/tern-host.mjs",ROOT/"targets/web/contract-client.mjs",dist/wasm]
    data=[p.read_bytes() for p in files]
    return {"assets":len(files),"raw_bytes":sum(map(len,data)),
            "simulated_per_asset_gzip_bytes":sum(len(gzip.compress(b,mtime=0)) for b in data),
            "asset_sizes":dict(zip([p.name for p in files],map(len,data)))}
names=["ternscript-linux-x86_64","hello-linux-x86_64","terndb-linux-x86_64","hybrid-server-linux-x86_64","hybrid-ui.wasm","todo-server-linux-x86_64","todo-ui.wasm","postgres-linux-x86_64","redis-linux-x86_64"]
sizes={n:bytesize(dist/n) for n in names}
sizes["tailwind-counter.wasm"]=bytesize(dist/"tailwind-counter.wasm")
sizes["mariadb-linux-x86_64"]=bytesize(dist/"mariadb-linux-x86_64")
sizes["mariadb-write-linux-x86_64"]=bytesize(dist/"mariadb-write-linux-x86_64")
sizes["mongodb-linux-x86_64"]=bytesize(dist/"mongodb-linux-x86_64")
sizes["mongodb-write-linux-x86_64"]=bytesize(dist/"mongodb-write-linux-x86_64")
sizes["firestore-linux-x86_64"]=bytesize(dist/"firestore-linux-x86_64")
sizes["firestore-write-linux-x86_64"]=bytesize(dist/"firestore-write-linux-x86_64")
sizes["firestore-cloud-linux-x86_64"]=bytesize(dist/"firestore-cloud-linux-x86_64")
sizes["firestore-cloud-write-linux-x86_64"]=bytesize(dist/"firestore-cloud-write-linux-x86_64")
sizes["mongodb-mutation-linux-x86_64"]=bytesize(dist/"mongodb-mutation-linux-x86_64")
sizes["firestore-mutation-linux-x86_64"]=bytesize(dist/"firestore-mutation-linux-x86_64")
sizes["firestore-cloud-mutation-linux-x86_64"]=bytesize(dist/"firestore-cloud-mutation-linux-x86_64")
sizes["firestore-api-linux-x86_64"]=bytesize(dist/"firestore-api-linux-x86_64")
sizes["nested-types-linux-x86_64"]=bytesize(dist/"nested-types-linux-x86_64")
sizes["nested-types.wasm"]=bytesize(dist/"nested-types.wasm")
sizes["components.wasm"]=bytesize(dist/"components.wasm")
component_assets=[(ROOT/"examples/components"/name).read_bytes() for name in ["index.html","style.css","app.mjs","app.wasm","tern-host.mjs"]]
component_size={"raw_bytes":sum(map(len,component_assets)),"simulated_per_asset_gzip_bytes":sum(len(gzip.compress(x,mtime=0)) for x in component_assets),"assets":len(component_assets)}
sizes["hydrated-server-linux-x86_64"]=bytesize(dist/"hydrated-server-linux-x86_64")
sizes["hydrated-ui.wasm"]=bytesize(dist/"hydrated-ui.wasm")
hydration_assets=[(ROOT/"examples/hydrated/ui"/name).read_bytes() for name in ["index.html","style.css","app.mjs","app.wasm"]]+[(ROOT/"targets/wasm/tern-host.mjs").read_bytes()]
hydration_size={"raw_bytes":sum(map(len,hydration_assets)),"simulated_per_asset_gzip_bytes":sum(len(gzip.compress(x,mtime=0)) for x in hydration_assets),"assets":len(hydration_assets)}
sizes["context-tasks-linux-x86_64"]=bytesize(dist/"context-tasks-linux-x86_64")
sizes["scoped-users-linux-x86_64"]=bytesize(dist/"scoped-users-linux-x86_64")
baseline=json.loads((ROOT/"docs/size-alpha55-baseline.json").read_text())
report={"artifact_bytes":sizes,"delta_vs_alpha55_bytes":{n:sizes[n]-v for n,v in baseline.items()},
        "compiler_shared_link_closure":closure(dist/names[0]),
        "sqlite_server_shared_link_closure":closure(dist/names[3]),
        "postgres_app_shared_link_closure":closure(dist/"postgres-linux-x86_64"),
        "redis_app_shared_link_closure":closure(dist/"redis-linux-x86_64"),
        "mariadb_app_shared_link_closure":closure(dist/"mariadb-linux-x86_64"),
        "developer_prebuilt_files_bytes":sizes[names[0]]+sum(bytesize(p) for p in dist.glob("libtern_*.a")),
        "developer_profile_core_bytes":sizes[names[0]],
        "developer_profile_redis_bytes":sizes[names[0]]+bytesize(dist/"libtern_redis.a"),
        "mongodb_app_shared_link_closure":closure(dist/"mongodb-linux-x86_64"),
        "firestore_app_shared_link_closure":closure(dist/"firestore-linux-x86_64"),
        "developer_profile_firestore_web_bytes":sizes[names[0]]+bytesize(dist/"libtern_firestore_web.a"),
        "developer_profile_firestore_bytes":sizes[names[0]]+bytesize(dist/"libtern_firestore.a"),
        "developer_profile_mongodb_bytes":sizes[names[0]]+bytesize(dist/"libtern_mongodb.a"),
        "developer_profile_mariadb_bytes":sizes[names[0]]+bytesize(dist/"libtern_mariadb.a"),
        "developer_profile_sqlite_bytes":sizes[names[0]]+bytesize(dist/"libtern_db.a"),
        "frontend_hydration":hydration_size,
        "frontend_components":component_size,
        "frontend_hybrid":frontend("hybrid_fullstack","hybrid-ui.wasm"),
        "frontend_todo":frontend("todo","todo-ui.wasm"),
        "tailwind_counter_browser":json.loads((ROOT/"docs/tailwind-browser-alpha43.json").read_text()),
        "limits":"Raw and gzip estimate for static frontend assets, excluding HTTP headers, API data and DB/logs. Dev HTTP currently uses no-store. Compiler shared closure excludes linker, headers, and tools; full clean installation/build-cache budget and production compressed/cached network measurements remain outstanding; see browser-size-alpha55.json for real local cold/reload transfer. PostgreSQL libpq dynamically loaded when used; runtime closure above excludes operator-installed libpq itself. Redis embeds Rustls and requires independently installed Redis server; MariaDB, MongoDB and Firestore connectors are lazy and require independently installed system libraries; see mongodb-dependency-size-alpha46.json for actual driver shared closure."}
assert not report["sqlite_server_shared_link_closure"]["libpq_linked"]
# Keep the original comparison visible. Alpha.65 changes SQLite and Rust to
# remediate known security advisories; the old absolute-size guard cannot
# distinguish that dependency change from unrelated optional-driver overhead.
# Use an explicit measured reference for exactly the patched dependency set,
# retain the same 1% *growth* guard, and never relax driver link-isolation tests.
name="terndb-linux-x86_64"
report["original_alpha55_1pct_guard_pass"]=abs(report["delta_vs_alpha55_bytes"][name]) <= baseline[name]//100
reference=json.loads((ROOT/"docs/size-security-baseline-alpha65.json").read_text())
lock=tomllib.loads((ROOT/"Cargo.lock").read_text())["package"]
locked={p["name"]:p["version"] for p in lock if p["name"] in reference["dependencies"]}
channel=tomllib.loads((ROOT/"rust-toolchain.toml").read_text())["toolchain"]["channel"]
assert locked==reference["dependencies"] and channel==reference["toolchain"], "dependency/toolchain baseline changed: measure and document explicitly"
report["security_baseline_alpha65"]=reference
report["delta_vs_security_baseline_bytes"]=sizes[name]-reference["baseline_bytes"]
assert sizes[name] <= reference["baseline_bytes"] + reference["baseline_bytes"]//100, "SQLite reference growth exceeds 1% beyond security baseline"
compact=os.environ.get("TERN_COMPACT_DB_ARTIFACT")
if compact:
    path=pathlib.Path(compact)
    compact_bytes=bytesize(path)
    report["sqlite_compact_security_variant"]={"bytes":compact_bytes,"delta_vs_prior_alpha55_bytes":compact_bytes-baseline[name],"system_library_closure":closure(path)}
    assert not report["sqlite_compact_security_variant"]["system_library_closure"]["libpq_linked"]
    assert compact_bytes <= baseline[name] + baseline[name]//100, "compact SQLite reference exceeds historical footprint budget"
    report["sqlite_compact_security_variant"]["historical_budget_pass"]=True
assert not report["postgres_app_shared_link_closure"]["libpq_linked"]
assert not report["redis_app_shared_link_closure"]["libpq_linked"]
assert not any("libmariadb" in subprocess.check_output(["ldd",dist/n],text=True) for n in ("terndb-linux-x86_64","postgres-linux-x86_64","redis-linux-x86_64","mariadb-linux-x86_64","hybrid-server-linux-x86_64"))
assert not any(any(dep in subprocess.check_output(["ldd",dist/n],text=True) for dep in ("libmongoc","libbson","libcurl")) for n in [n for n in names if not n.endswith(".wasm")]+["mariadb-linux-x86_64","mongodb-linux-x86_64","mongodb-write-linux-x86_64","firestore-linux-x86_64","firestore-write-linux-x86_64","firestore-cloud-linux-x86_64","firestore-cloud-write-linux-x86_64","mongodb-mutation-linux-x86_64","firestore-mutation-linux-x86_64","firestore-cloud-mutation-linux-x86_64"])
print(json.dumps(report,indent=2))
