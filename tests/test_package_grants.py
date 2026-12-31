#!/usr/bin/env python3
"""Exercise all package manifest capability boundaries through the native CLI."""
import hashlib
import json
import os
import pathlib
import subprocess
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[1]
CLI = pathlib.Path(os.environ.get('TERN_TEST_CLI', ROOT/'target/release/ternscript')).resolve()
BASE = '[project]\nname="packtest"\nversion="1.2.3"\n'
APP = '[project]\nname="app"\nversion="1.0.0"\n'
SOURCE = 'pub fn value()->Int=42\n'
PERMISSIONS = [
    'network_listen=["127.0.0.1:8088"]', 'network_bearer=true',
    'network_tls=true', 'network_hydrate=true', 'network_users=true',
    'database_memory=true', 'database_store="store"', 'database_postgres="ledger"',
    'database_postgres_write=true', 'database_redis="ledger"',
    'database_mariadb="ledger"', 'database_mariadb_write=true',
    'database_mongodb="ledger"', 'database_mongodb_write=true',
    'database_mongodb_delete=true', 'database_firestore_emulator="demo-ledger"',
    'database_firestore_emulator_write=true', 'database_firestore_emulator_http_read=true',
    'database_firestore_emulator_delete=true', 'database_firestore_cloud="project-ledger"',
    'database_firestore_cloud_auth="firebase_id"', 'database_firestore_cloud_write=true',
    'database_firestore_cloud_delete=true', 'database_firestore_cloud_http_read=true', 'filesystem_read=["note.txt"]',
    'process_args=true', 'stdin_read=true', 'ui_dom=true', 'task_schedule=true',
    '[permissions.api_contracts.api]\ncontract="contract.json"\nendpoint=0',
]
checks = 0

def call(cwd, *args, ok=True, why=None):
    global checks
    r = subprocess.run([CLI, *args], cwd=cwd, text=True, capture_output=True, timeout=30)
    assert (r.returncode == 0) == ok, (args, r.stdout, r.stderr)
    if why:
        assert why in r.stderr+r.stdout, (args, r.stdout, r.stderr)
    checks += 1
    return r


def sha(s):
    return hashlib.sha256(s.encode()).hexdigest()


def archive(path, manifest, version='1.2.3'):
    path.write_text(json.dumps(dict(format=1, name='packtest', version=version,
        manifest=manifest, source=SOURCE, manifest_sha256=sha(manifest),
        source_sha256=sha(SOURCE))))

for perm in PERMISSIONS:
    with tempfile.TemporaryDirectory(prefix='tern-pkg-grants-') as d:
        root=pathlib.Path(d); app=root/'app'; lib=app/'local'; lib.mkdir(parents=True)
        manifest=BASE+'[permissions]\n'+perm+'\n'
        (lib/'ternscript.toml').write_text(manifest);(lib/'main.tern').write_text(SOURCE)
        (app/'ternscript.toml').write_text(APP); (app/'main.tern').write_text('use packtest\nprint(packtest.value())\n')
        package=lib/'packtest-1.2.3.ternpkg'
        call(lib,'pkg','pack',ok=False,why='package may not grant its own capabilities')
        assert not package.exists()
        call(app,'pkg','add','local',ok=False,why='package cannot grant its own permissions')
        assert (app/'ternscript.toml').read_text()==APP and not (app/'ternscript.lock').exists()
        archive(package,manifest)
        call(app,'pkg','install',str(package),ok=False,why='package may not grant its own capabilities')
        assert (app/'ternscript.toml').read_text()==APP and not (app/'packages').exists() and not (app/'ternscript.lock').exists()
        declared=APP+'[dependencies]\npacktest={path="local",version="1.2.3"}\n'
        (app/'ternscript.toml').write_text(declared)
        call(app,'pkg','lock',ok=False,why='package cannot grant its own permissions')
        assert not (app/'ternscript.lock').exists()
        # Even a manually crafted exact lock cannot bypass the resolver.
        lock=json.dumps({'format':1,'packages':[dict(name='packtest',version='1.2.3',path='local',manifest_sha256=sha(manifest),source_sha256=sha(SOURCE))]})
        (app/'ternscript.lock').write_text(lock)
        call(app,'check',ok=False,why='package cannot grant its own permissions')
        assert (app/'ternscript.toml').read_text()==declared and (app/'ternscript.lock').read_text()==lock

with tempfile.TemporaryDirectory(prefix='tern-pkg-grants-allow-') as d:
    root=pathlib.Path(d);app=root/'app';lib=root/'lib';app.mkdir();lib.mkdir()
    inert='[permissions]\nnetwork_listen=[]\nnetwork_bearer=false\nnetwork_hydrate=false\ndatabase_mongodb_write=false\ndatabase_firestore_cloud_delete=false\nfilesystem_read=[]\nnetwork_connect=[]\nfilesystem_write=[]\nenvironment=[]\nprocess=false\nffi=false\n'
    (lib/'ternscript.toml').write_text(BASE+inert);(lib/'main.tern').write_text(SOURCE)
    (app/'ternscript.toml').write_text(APP);(app/'main.tern').write_text('use packtest\nprint(packtest.value())\n')
    call(lib,'pkg','pack');call(app,'pkg','install',str(lib/'packtest-1.2.3.ternpkg'))
    assert call(app,'run','--locked').stdout=='42\n'
    for invalid in ['+1.2.3','1.+2.3','1.2.+3','01.2.3','4294967296.2.3','1.2']:
        (lib/'ternscript.toml').write_text(BASE.replace('1.2.3',invalid))
        call(lib,'pkg','pack',ok=False,why='exact numeric X.Y.Z')
print(f'PASS {checks} real CLI operations across {len(PERMISSIONS)} active capability grants; pack/add/install/lock/check denied before writes; inert settings and locked native output 42 accepted.')
