#!/usr/bin/env python3
import pathlib, socket, subprocess, tempfile, os
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
with socket.socket() as s:s.bind(("127.0.0.1",0));port=s.getsockname()[1]
with tempfile.TemporaryDirectory() as d:
 p=pathlib.Path(d);file=p/"main.tern";exe=p/"server";schema=p/"contracts.json"
 file.write_text((ROOT/"examples/typed_contract/main.tern").read_text().replace("8092",str(port)).replace("invoice,10","invoice,2"))
 (p/"ternscript.toml").write_text(f'[permissions]\nnetwork_listen=["127.0.0.1:{port}"]\n')
 schema.write_bytes(subprocess.check_output([CLI,"contracts",file]))
 subprocess.run([CLI,"build",file,"-o",exe],check=True)
 server=subprocess.Popen([exe],env={**os.environ,"TERN_ALLOW_LISTEN":f"127.0.0.1:{port}"},stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
 try:
  assert "listening" in server.stderr.readline()
  subprocess.run(["node",ROOT/"tests/test_contract_client.mjs",schema,f"http://127.0.0.1:{port}"],check=True,timeout=15)
  out,err=server.communicate(timeout=5)
  assert server.returncode==0 and out=="0\n",(out,err)
 finally:
  if server.poll() is None:server.kill();server.wait()
