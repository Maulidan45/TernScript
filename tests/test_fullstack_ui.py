#!/usr/bin/env python3
import pathlib,tempfile,os,json,socket,subprocess,shutil
ROOT=pathlib.Path(__file__).resolve().parents[1];CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
def free():
 with socket.socket() as s:s.bind(("127.0.0.1",0));return s.getsockname()[1]
with tempfile.TemporaryDirectory() as d:
 p=pathlib.Path(d);backend=free();origin=free()
 while origin==backend:origin=free()
 store=p/"store";store.mkdir(mode=0o700)
 src=p/"main.tern";exe=p/"backend"
 src.write_text((ROOT/"examples/persistent_counter/main.tern").read_text().replace("8093",str(backend)).replace("increment,10","increment,1"))
 (p/"ternscript.toml").write_text(f'[permissions]\ndatabase_store="counter"\nnetwork_listen=["127.0.0.1:{backend}"]\n')
 schema=subprocess.check_output([CLI,"contracts",src])
 subprocess.run([CLI,"build",src,"-o",exe],check=True)
 # Two backend requests are needed in first phase, one in second; distinct verified builds.
 src.write_text(src.read_text().replace("increment,1","increment,2"))
 exe2=p/"backend-two";subprocess.run([CLI,"build",src,"-o",exe2],check=True)
 ui=p/"ui";shutil.copytree(ROOT/"examples/persistent_counter/ui",ui)
 (ui/"contracts.json").write_bytes(schema)
 wasm=ui/"app.wasm"
 subprocess.run([CLI,"build",ui/"main.tern","--target","wasm","-o",wasm],check=True)
 # The actual reference proxy uses fixed assets relative to its location.
 shutil.copy(ROOT/"examples/persistent_counter/dev.mjs",p/"dev.mjs")
 proxy=subprocess.Popen(["node",p/"dev.mjs",str(origin),str(backend)],stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
 try:
  line=proxy.stdout.readline();assert "development origin" in line,line
  env={**os.environ,"TERN_ALLOW_DB_STORE":"counter","TERN_DB_STORE_DIR":str(store),"TERN_ALLOW_LISTEN":f"127.0.0.1:{backend}"}
  for mode,bin in [("first",exe2),("restart",exe)]:
   srv=subprocess.Popen([bin],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
   try:
    line=srv.stderr.readline();assert "listening" in line,line
    subprocess.run(["node",ROOT/"tests/test_fullstack_ui.mjs",f"http://127.0.0.1:{origin}",wasm,ui/"contracts.json",mode],check=True,timeout=25)
    out,err=srv.communicate(timeout=5);assert srv.returncode==0 and out=="0\n",(out,err)
   finally:
    if srv.poll() is None:srv.kill();srv.wait()
 finally:
  if proxy.poll() is None:proxy.terminate();proxy.wait(timeout=5)
 print("Reference full-stack app: actual compiled Wasm + simulated DOM + local origin proxy + native TernScript backend + durable TernDB; two real POST writes and reload after restart.")
