#!/usr/bin/env python3
"""Real same-origin local Chrome cold/reload transfer (not production CDN)."""
import json,os,pathlib,tempfile
from playwright.sync_api import sync_playwright
from hybrid_fixture import fixture as hybrid
from todo_fixture import fixture as todo,CLI,BASE,running
CHROME=str(pathlib.Path(os.environ["TERN_CHROME_HEADLESS"]).resolve(strict=True))
report={}
for name,fixture in (("hybrid",hybrid),("todo",todo)):
    with tempfile.TemporaryDirectory() as d:
        root=pathlib.Path(d)
        project,backend,dev,store,env=fixture(root/"app")
        origin=f"http://127.0.0.1:{dev}"
        cache=root/"cache";cache.mkdir()
        with running([CLI,"dev",project,"--port",str(dev)],env,root/"server.log",origin),sync_playwright() as p:
            browser=p.chromium.launch(executable_path=CHROME,headless=True,chromium_sandbox=True,args=["--disable-background-networking","--disable-component-update","--disable-sync"],env={**BASE,"XDG_CACHE_HOME":str(cache)})
            try:
                page=browser.new_page()
                results={}
                for mode in ("cold","reload"):
                    res=page.goto(origin+"/",wait_until="load") if mode=="cold" else page.reload(wait_until="load")
                    assert res.status==200 and res.headers["cache-control"]=="no-store"
                    page.locator("#status").filter(has_text="Ready").wait_for(state="visible",timeout=8000)
                    rows=page.evaluate("""() => [...performance.getEntriesByType('navigation'),...performance.getEntriesByType('resource')].filter(x=>new URL(x.name).origin===location.origin).map(x=>({path:new URL(x.name).pathname,transfer:x.transferSize,encoded:x.encodedBodySize,decoded:x.decodedBodySize}))""")
                    names={r["path"] for r in rows}
                    assert {"/","/app.wasm","/app.mjs","/style.css","/contracts.json","/tern-host.mjs","/contract-client.mjs"}<=names,(name,rows)
                    results[mode]={"requests":len(rows),"transfer_bytes":sum(r["transfer"] for r in rows),"encoded_body_bytes":sum(r["encoded"] for r in rows),"decoded_body_bytes":sum(r["decoded"] for r in rows),"resources":rows}
                report[name]=results
            finally:browser.close()
report["limits"]="PerformanceResourceTiming in local sandbox-enabled Chrome, actual dev no-store response; includes same-origin API requests by the ready event and HTTP header estimate. No CDN, compression, or production cache claim."
print(json.dumps(report,indent=2))
