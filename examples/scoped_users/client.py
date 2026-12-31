"""Demo client: load local throwaway credentials and verify local HTTPS."""
import http.client,json,pathlib,ssl,sys
private=pathlib.Path(sys.argv[1])
context=ssl.create_default_context(cafile=str(private/"cert.pem"))
credentials={line.split(" ")[0]:line.split(" ")[1] for line in (private/"users").read_text().splitlines()}
def request(user,method,path,body=None):
    headers={"Authorization":"Bearer "+credentials[str(user)]}
    if body is not None:headers["Content-Type"]="application/json"
    c=http.client.HTTPSConnection("localhost",8140,context=context,timeout=4)
    c.request(method,path,body=json.dumps(body) if body is not None else None,headers=headers)
    response=c.getresponse()
    print(response.status,response.read().decode())
    c.close()
request(1,"POST","/write/1",{"claimed":2})
request(2,"POST","/write/1",{"claimed":1})
request(1,"GET","/count/0")
request(2,"GET","/count/0")
