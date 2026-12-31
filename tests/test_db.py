#!/usr/bin/env python3
"""Actual SQLite execution through generated native code. No external DB."""
import os,pathlib,subprocess,tempfile
ROOT=pathlib.Path(__file__).resolve().parents[1];CLI=pathlib.Path(os.environ.get("TERN_TEST_CLI",ROOT/"target/release/ternscript")).resolve()
SRC='''use std.db
db.exec("CREATE TABLE items (value TEXT)")
db.bind_text("INSERT INTO items(value) VALUES (?)", "hello'); DROP TABLE items; --")
print(db.query("SELECT count(*) FROM items"))
print(db.query("SELECT length(value) FROM items"))
'''
def test(code,grant=True):
    with tempfile.TemporaryDirectory() as d:
        p=pathlib.Path(d);source=p/"main.tern";source.write_text(code)
        (p/"ternscript.toml").write_text('[permissions]\ndatabase_memory=true\nnetwork_listen=["127.0.0.1:8888"]\n')
        env=os.environ.copy();env.pop("TERN_ALLOW_DB",None)
        if grant:env["TERN_ALLOW_DB"]="memory"
        return subprocess.run([CLI,"run",source],env=env,text=True,capture_output=True,timeout=10)
r=test(SRC);assert r.returncode==0 and r.stdout=="1\n29\n",r
r=test(SRC,False);assert r.returncode==72 and "permission denied" in r.stderr,r
for sql in ['ATTACH DATABASE "/tmp/tern-unauthorized.sqlite" AS other','PRAGMA temp_store=FILE','CREATE VIRTUAL TABLE docs USING fts5(x)','SELECT load_extension("not-a-library")']:
    code='use std.db\ndb.exec("'+sql.replace('"','\\"')+'")'
    r=test(code);assert r.returncode==72 and "TERN-R0301" in r.stderr,r
r=test('use std.db\nprint(db.query("SELECT 1 UNION ALL SELECT 2"))');assert r.returncode==72,r
r=test('use std.db\nprint(db.query("WITH RECURSIVE t(x) AS (VALUES(1) UNION ALL SELECT x+1 FROM t) SELECT sum(x) FROM t"))');assert r.returncode==72,r
r=test('use std.db\nuse std.http\nprint(db.query("SELECT 42"))\nprint(http.serve(8888,"x",1))');assert r.returncode==0 and r.stdout=="42\n77\n",r
assert not pathlib.Path("/tmp/tern-unauthorized.sqlite").exists()
print("DB: actual SQLite prepared binding, injection stays data, default denial, ATTACH/PRAGMA/extension/vtable denied, one-row and instruction budget, combined HTTP+DB linking passed.")
