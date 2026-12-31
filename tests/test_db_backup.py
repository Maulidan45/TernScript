#!/usr/bin/env python3
"""Real TernDB offline snapshots, safe backup/restore and exact restored reads."""
import fcntl,hashlib,os,pathlib,sqlite3,subprocess,tempfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
CLI=pathlib.Path(os.environ.get('TERN_TEST_CLI',ROOT/'target/release/ternscript')).resolve()
checks=0

def call(args,ok=True,env=None):
 global checks
 r=subprocess.run(list(map(str,args)),capture_output=True,text=True,timeout=45,env=env)
 assert (r.returncode==0)==ok,(args,r.returncode,r.stdout,r.stderr);checks+=1;return r
with tempfile.TemporaryDirectory(prefix='tern-backup-') as d:
 root=pathlib.Path(d).resolve();project=root/'project';project.mkdir();src=project/'main.tern';(project/'ternscript.toml').write_text('[permissions]\ndatabase_store="notes"\n')
 stores=[root/n for n in ('live','backup','restore','bad','locked','deepbad')]
 for store in stores:store.mkdir(mode=0o700)
 live,back,restore,bad,locked,deepbad=stores;backup=back/'notes-backup.terndb';snap=live/'notes.terndb'
 env={**os.environ,'TERN_ALLOW_DB_STORE':'notes','TERN_DB_STORE_DIR':str(live)}
 def run(s,dir=live,want=None):
  src.write_text('use std.db\nuse std.text\nassert(db.open_store("notes")==0)\n'+s)
  r=call([CLI,'run',src,'--profile','size'],env={**env,'TERN_DB_STORE_DIR':str(dir)})
  if want is not None:assert r.stdout==want,r
 def backup_to(path,store=live,ok=True):return call([CLI,'db','backup','notes','--from',store,'-o',path],ok)
 def restore_from(path,dir=restore,ok=True):return call([CLI,'db','restore','notes','--from',path,'--to',dir],ok)
 def verify(data,expected):
  assert data[:8]==b'TERNDB1\0' and data[8:40]==hashlib.sha256(data[40:]).digest()
  db=root/'inspect.sqlite';db.write_bytes(data[40:]);
  with sqlite3.connect(f'file:{db}?mode=ro',uri=True) as c:assert c.execute('pragma integrity_check').fetchone()==('ok',);assert c.execute('select id,body from notes order by id').fetchall()==expected
 run('let migrated=db.migrate(1,"CREATE TABLE notes(id INTEGER PRIMARY KEY, body TEXT NOT NULL)")\nlet t=text.new("original 🌊")\nprint(db.bind_int_text("INSERT INTO notes VALUES(?1,?2)",1,t))',want='1\n')
 data=snap.read_bytes();verify(data,[(1,'original 🌊')]);backup_to(backup);assert backup.read_bytes()==data and backup.stat().st_mode&0o777==0o600
 backup_to(backup,ok=False);assert backup.read_bytes()==data
 with (live/'notes.lock').open('r+b') as f:
  fcntl.flock(f,fcntl.LOCK_EX|fcntl.LOCK_NB);backup_to(back/'blocked.terndb',ok=False);assert not (back/'blocked.terndb').exists()
 run('let t=text.new("after backup")\nprint(db.bind_int_text("INSERT INTO notes VALUES(?1,?2)",2,t))',want='1\n')
 live_data=snap.read_bytes();verify(live_data,[(1,'original 🌊'),(2,'after backup')]);assert live_data!=data
 restore_from(backup);copy=restore/'notes.terndb';assert copy.read_bytes()==data and copy.stat().st_mode&0o777==0o600
 run('print(db.query("SELECT count(*) FROM notes"))\nlet t=db.query_text_int("SELECT body FROM notes WHERE id=?1",1)\ntext.print(t)',restore,'1\noriginal 🌊\n')
 restore_from(backup,ok=False);assert copy.read_bytes()==data and snap.read_bytes()==live_data
 corrupt=back/'corrupt.terndb';corrupt.write_bytes(data[:-1]+bytes([data[-1]^1]));corrupt.chmod(0o600);restore_from(corrupt,bad,False);assert not (bad/'notes.terndb').exists()
 # A recomputed outer checksum is not sufficient for obvious malformed
 # SQLite headers or schema b-tree pages.
 for label,offset,new in (("page-kind",100,255),("page-count",31,255),("fractions",21,63),("cell-fragment",107,61)):
  body=bytearray(data[40:]);body[offset]=new
  resealed=back/(label+".terndb");resealed.write_bytes(data[:8]+hashlib.sha256(body).digest()+body);resealed.chmod(0o600)
  restore_from(resealed,bad,False);assert not (bad/"notes.terndb").exists()
 # A valid envelope is not a cryptographic trust guarantee or full SQLite
 # integrity proof. A corrupt later b-tree page must still fail closed on open.
 body=bytearray(data[40:]);body[4096]=255
 deep=back/'deep-page.terndb';deep.write_bytes(data[:8]+hashlib.sha256(body).digest()+body);deep.chmod(0o600)
 restore_from(deep,deepbad)
 src.write_text('use std.db\nassert(db.open_store("notes")==0)\nprint(db.query("SELECT count(*) FROM notes"))')
 denied=call([CLI,'run',src,'--profile','size'],False,env={**env,'TERN_DB_STORE_DIR':str(deepbad)})
 assert denied.returncode==72 and 'integrity' in denied.stderr,denied
 symlink=back/'symlink.terndb';symlink.symlink_to(backup);restore_from(symlink,bad,False)
 hard=back/'hard.terndb';os.link(backup,hard);restore_from(backup,bad,False);hard.unlink()
 backup.chmod(0o644);restore_from(backup,bad,False);backup.chmod(0o600)
 public=root/'public';public.mkdir(mode=0o755);backup_to(public/'notes.terndb',ok=False)
 link=root/'link';link.symlink_to(live,target_is_directory=True);backup_to(back/'link.terndb',link,False)
 lock=locked/'notes.lock';lock.touch(mode=0o600)
 with lock.open('r+b') as f:
  fcntl.flock(f,fcntl.LOCK_EX|fcntl.LOCK_NB);restore_from(backup,locked,False);assert not (locked/'notes.terndb').exists()
 call([CLI,'db','backup','../notes','--from',live,'-o',back/'wrong.terndb'],False)
 assert snap.read_bytes()==live_data and backup.read_bytes()==data
 # Exercise a real larger serialized sqlite_schema interior b-tree. This
 # guards compatibility with valid multi-page stores under strict validation.
 wide=root/'wide';wide.mkdir(mode=0o700);wide_restore=root/'wide_restore';wide_restore.mkdir(mode=0o700)
 (project/'ternscript.toml').write_text('[permissions]\ndatabase_store="wide"\n')
 code=['use std.db','assert(db.open_store("wide")==0)']
 for i in range(1,13):
  sql="; ".join(f"CREATE TABLE item_{i}_{j}(id INTEGER PRIMARY KEY, name TEXT NOT NULL, created INTEGER, flag INTEGER)" for j in range(10))
  code.append(f'let migrated_{i}=db.migrate({i},"{sql}")')
 code.append('print(db.version())');src.write_text("\n".join(code))
 wenv={**env,'TERN_ALLOW_DB_STORE':'wide','TERN_DB_STORE_DIR':str(wide)}
 assert call([CLI,'run',src,'--profile','size'],env=wenv).stdout=='12\n'
 widefile=wide/'wide.terndb';assert widefile.read_bytes()[140]==5
 widebackup=back/'wide.terndb'
 call([CLI,'db','backup','wide','--from',wide,'-o',widebackup])
 call([CLI,'db','restore','wide','--from',widebackup,'--to',wide_restore])
 assert widebackup.read_bytes()==widefile.read_bytes()==(wide_restore/'wide.terndb').read_bytes()
 src.write_text('use std.db\nassert(db.open_store("wide")==0)\nprint(db.version())')
 assert call([CLI,'run',src,'--profile','size'],env={**wenv,'TERN_DB_STORE_DIR':str(wide_restore)}).stdout=='12\n'

print(f'PASS {checks} actual offline TernDB backup/restore CLI operations; integrity, exact restored rows, lock, permissions, symlink/hardlink, never overwrite.')
