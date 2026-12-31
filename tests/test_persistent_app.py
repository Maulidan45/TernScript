#!/usr/bin/env python3
import pathlib,tempfile,os,json,socket,subprocess,hashlib
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
with tempfile.TemporaryDirectory() as d:
 p=pathlib.Path(d);store=p/"store";store.mkdir(mode=0o700)
 with socket.socket() as s:s.bind(("127.0.0.1",0));port=s.getsockname()[1]
 src=p/"main.tern";exe=p/"server";schema=p/"contracts.json"
 src.write_text((ROOT/"examples/persistent_counter/main.tern").read_text().replace("8093",str(port)).replace("increment,10","increment,1"))
 (p/"ternscript.toml").write_text(f'[permissions]\ndatabase_store="counter"\nnetwork_listen=["127.0.0.1:{port}"]\n')
 schema.write_bytes(subprocess.check_output([CLI,"contracts",src]))
 context=json.loads(subprocess.check_output([CLI,"context",src]))
 assert context["effects"]["database_stores"]==["counter"] and "database.store" in context["effects"]["required"]
 subprocess.run([CLI,"build",src,"-o",exe],check=True)
 env={**os.environ,"TERN_ALLOW_DB_STORE":"counter","TERN_DB_STORE_DIR":str(store),"TERN_ALLOW_LISTEN":f"127.0.0.1:{port}"}
 for delta,expected in [(5,5),(7,12),(-2,10)]:
  server=subprocess.Popen([exe],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
  try:
   line=server.stderr.readline();assert "listening" in line,line
   subprocess.run(["node",ROOT/"tests/test_persistent_app.mjs",schema,f"http://127.0.0.1:{port}",str(expected),str(delta)],check=True,timeout=15)
   out,err=server.communicate(timeout=5)
   assert server.returncode==0 and out=="0\n",(out,err)
  finally:
   if server.poll() is None:server.kill();server.wait()
 assert (store/"counter.terndb").read_bytes().startswith(b"TERNDB1\0")
 print("Persistent full-stack app PASS: real schema-valid Node POSTs, counter survives two process restarts, migration idempotent, durable snapshot.")
