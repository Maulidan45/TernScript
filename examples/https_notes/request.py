"""HTTPS loopback CLI: verify explicit trusted cert and hostname. Never print token."""
import http.client,json,os,pathlib,ssl,sys
token=pathlib.Path(os.environ["TERN_HTTP_BEARER_FILE"]).read_text().strip()
context=ssl.create_default_context(cafile=os.environ["TERN_HTTP_TLS_CERT_FILE"])
method=sys.argv[1].upper();path=sys.argv[2]
if method not in ("GET","POST") or not path.startswith("/") or len(path)>256:
    raise SystemExit("Use GET /notes/42 or POST /notes/42 text")
body=json.dumps({"text":sys.argv[3]},ensure_ascii=False).encode() if method=="POST" else None
headers={"Authorization":"Bearer "+token}
if body is not None:headers["Content-Type"]="application/json"
conn=http.client.HTTPSConnection("localhost",8101,context=context,timeout=5)
try:
    conn.request(method,path,body=body,headers=headers)
    r=conn.getresponse();data=r.read(65537)
    if len(data)>65536:raise SystemExit("Response too large")
    print(r.status,data.decode("utf8"))
finally:conn.close()
