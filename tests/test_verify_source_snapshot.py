#!/usr/bin/env python3
"""Independent Git tree and malformed-archive tests for snapshot verification."""
import hashlib
import pathlib
import stat
import subprocess
import tempfile
import warnings
import sys
import zipfile
sys.path.insert(0,str(pathlib.Path(__file__).resolve().parents[1]/"benchmarks"))
from verify_source_snapshot import verify,verify_directory

checks=0

def check(condition):
    global checks
    assert condition;checks+=1

def deny(fn):
    try:fn()
    except (ValueError,OSError,zipfile.BadZipFile):check(True);return
    raise AssertionError('invalid snapshot accepted')

commit='1'*40
prefix='TernScript-'+commit+'/'
with tempfile.TemporaryDirectory(prefix='tern-snapshot-test-') as d:
    t=pathlib.Path(d).resolve();repo=t/'repo';repo.mkdir()
    (repo/'a').mkdir();(repo/'a'/'nested.tern').write_text('print(42)\n')
    (repo/'a.txt').write_bytes(b'file');(repo/'run.sh').write_bytes(b'#!/bin/sh\nexit 0\n');(repo/'run.sh').chmod(0o755)
    subprocess.run(['git','init','-q',repo],check=True)
    subprocess.run(['git','-C',repo,'add','a','a.txt','run.sh'],check=True)
    tree=subprocess.check_output(['git','-C',repo,'write-tree'],text=True).strip()
    entries=[('a/nested.tern',b'print(42)\n',0),('a.txt',b'file',0),('run.sh',b'#!/bin/sh\nexit 0\n',0o100755)]
    def make(label,values,comment=commit):
        p=t/(label+'.zip')
        with warnings.catch_warnings():
            warnings.simplefilter('ignore',UserWarning)
            with zipfile.ZipFile(p,'w',zipfile.ZIP_DEFLATED) as z:
                z.comment=comment.encode()
                for n,b,mode in values:
                    i=zipfile.ZipInfo(prefix+n);i.create_system=3 if mode else 0;i.external_attr=mode<<16 if mode else 32;z.writestr(i,b)
        return p,hashlib.sha256(p.read_bytes()).hexdigest()
    p,h=make('valid',entries)
    dest=t/'verified';r=verify(p,commit,tree,h,dest);check(r['tree_sha']==tree and r['tracked_files']==3);check(verify_directory(dest)==tree)
    deny(lambda:verify(p,commit,tree,'0'*64))
    deny(lambda:verify(p,commit,'0'*40,h))
    p2,h2=make('wrong-comment',entries,'2'*40);deny(lambda:verify(p2,commit,tree,h2))
    variants=[
      ('changed',[(n,b+b'!' if n=='a.txt' else b,m) for n,b,m in entries]),
      ('extra',entries+[('extra.txt',b'x',0)]),
      ('wrong-mode',[(n,b,0 if n=='run.sh' else m) for n,b,m in entries]),
      ('traversal',entries+[('../escape',b'x',0)]),
      ('absolute',entries+[('/escape',b'x',0)]),
      ('link',entries+[('link',b'a.txt',stat.S_IFLNK|0o777)]),
      ('duplicate',entries+[entries[0]]),
      ('empty-dir',entries+[('empty/',b'',0)]),
      ('git-dir',entries+[('.git/config',b'x',0)]),
      ('collision',entries+[('a',b'evil',0)]),
      ('backslash',entries+[('a\\bad',b'x',0)]),
    ]
    for label,values in variants:
        x,y=make(label,values);deny(lambda:verify(x,commit,tree,y))
    (dest/'run.sh').chmod(0o644);check(verify_directory(dest)!=tree);(dest/'run.sh').chmod(0o755)
    (dest/'extra').write_text('x');check(verify_directory(dest)!=tree);(dest/'extra').unlink()
    (dest/'link').symlink_to(dest/'a.txt');deny(lambda:verify_directory(dest));(dest/'link').unlink()
    check(verify_directory(dest)==tree)
print(f'PASS {checks} independent Git tree and snapshot verification checks')
