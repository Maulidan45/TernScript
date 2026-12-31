#!/usr/bin/env python3
"""Compare a developer-supplied baseline compiler with the new compiler.
No execution of example programs or external network/database services."""
import os, pathlib, subprocess
ROOT=pathlib.Path(__file__).resolve().parents[1]
OLD=pathlib.Path(os.environ['TERN_BASELINE_CLI']).resolve()
NEW=pathlib.Path(os.environ.get('TERN_TEST_CLI',ROOT/'target/release/ternscript')).resolve()
assert OLD.is_file() and NEW.is_file() and OLD!=NEW
sources=sorted((ROOT/'examples').rglob('*.tern'))+sorted((ROOT/'tests/language').glob('*.tern'))
checks=0;accepted=0;rejected=0
for file in sources:
    for target in ['native','wasm']:
        outputs=[subprocess.run([str(cli),'ir',str(file),'--target',target],cwd=ROOT,capture_output=True,timeout=20) for cli in [OLD,NEW]]
        a,b=outputs
        assert a.returncode==b.returncode,(file,target,a.returncode,b.returncode,a.stderr,b.stderr)
        if a.returncode==0:
            assert a.stdout==b.stdout,(file,target,'IR changed');accepted+=1
        else:
            assert a.stderr==b.stderr,(file,target,'diagnostic changed',a.stderr,b.stderr);rejected+=1
        checks+=1
print(f'PASS {checks} baseline target checks: {accepted} byte-identical IR, {rejected} identical rejections')
