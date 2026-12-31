#!/usr/bin/env python3
"""Verify a GitHub source ZIP against an independently verified commit/tree.

This is source byte evidence, not a Git clone or signature. The caller must
obtain the exact commit and tree through the authorized repository, and the
ZIP SHA256 through the trusted download. Only regular blobs are supported.
"""
import argparse
import hashlib
import json
import pathlib
import re
import stat
import zipfile

MAX_ZIP=256*1024*1024
MAX_EXPANDED=768*1024*1024
MAX_MEMBER=128*1024*1024
MAX_ENTRIES=15000

def require(ok,why):
    if not ok:raise ValueError(why)

def oid(kind,data):
    return hashlib.sha1(kind+b' '+str(len(data)).encode()+b'\0'+data).digest()

def safe_parts(name):
    require('\x00' not in name and '\\' not in name and not name.startswith('/'),'unsafe member name')
    parts=name.split('/')
    require(all(x and x not in ('.','..','.git') and ':' not in x for x in parts) and len(parts)<=32 and len(name.encode())<=2048,'unsafe member path')
    return parts

def root_tree(files):
    tree={}
    for rel,(mode,digest) in files.items():
        parts=safe_parts(rel);node=tree
        for part in parts[:-1]:
            node=node.setdefault(part,{})
            require(isinstance(node,dict),'file-directory collision')
        require(parts[-1] not in node,'duplicate or file-directory collision');node[parts[-1]]=(mode,digest)
    def collect(node):
        raw=b''
        for n,v in sorted(node.items(),key=lambda x:(x[0]+('/' if isinstance(x[1],dict) else '')).encode()):
            mode,dig=(b'40000',collect(v)) if isinstance(v,dict) else v
            raw+=mode+b' '+n.encode()+b'\0'+dig
        return oid(b'tree',raw)
    return collect(tree).hex()

def verify(archive,commit,expected_tree,expected_sha,extract=None):
    require(re.fullmatch('[0-9a-f]{40}',commit) and re.fullmatch('[0-9a-f]{40}',expected_tree) and re.fullmatch('[0-9a-f]{64}',expected_sha),'exact lowercase commit/tree/SHA256 required')
    p=pathlib.Path(archive);require(p.is_file() and not p.is_symlink() and p.stat().st_size<=MAX_ZIP,'invalid source ZIP')
    with p.open('rb') as f:
        require(hashlib.file_digest(f,'sha256').hexdigest()==expected_sha,'source archive SHA256 mismatch');f.seek(0)
        with zipfile.ZipFile(f) as z:
            # GitHub commit ZIP embeds full commit in its git-archive comment.
            require(z.comment==commit.encode(),'archive is not the specified commit')
            infos=z.infolist();require(1<=len(infos)<=MAX_ENTRIES,'invalid archive count')
            require(sum(i.file_size for i in infos)<=MAX_EXPANDED,'source archive expansion bound')
            seen=set();dirs=set();files={};root=None;members=[]
            for i in infos:
                name=i.filename;raw=i.orig_filename
                require(raw==name and name not in seen and not i.flag_bits&1 and i.file_size<=MAX_MEMBER,'invalid or duplicate ZIP member');seen.add(name)
                parts=safe_parts(name[:-1] if i.is_dir() else name)
                if root is None:root=parts[0];require(root.endswith('-'+commit),'archive root commit mismatch')
                require(parts[0]==root,'mixed archive roots')
                mode=i.external_attr>>16
                if i.is_dir():
                    require(i.file_size==0 and (mode==0 or stat.S_IFMT(mode)==stat.S_IFDIR),'invalid directory ZIP mode')
                    if len(parts)>1:dirs.add('/'.join(parts[1:]))
                    continue
                require(len(parts)>1,'missing archive root')
                # GitHub archives encode regular nonexecutable files as DOS 0;
                # executable files carry the exact Unix regular 100755 mode.
                require((i.create_system==0 and mode==0) or (i.create_system==3 and mode in (0o100644,0o100755)),'nonregular or unsupported ZIP mode')
                rel='/'.join(parts[1:]);require(rel not in files,'duplicate source path')
                h=hashlib.sha1(b'blob '+str(i.file_size).encode()+b'\0')
                count=0
                with z.open(i) as stream:
                    for b in iter(lambda:stream.read(1<<20),b''):h.update(b);count+=len(b)
                require(count==i.file_size,'ZIP member size mismatch')
                gm=b'100755' if mode==0o100755 else b'100644'
                files[rel]=(gm,h.digest());members.append((i,rel,gm))
            require(not (set(files)&dirs),'directory/file overlap')
            require(all(any(x.startswith(d+'/') for x in files) for d in dirs),'untracked empty directory')
            actual=root_tree(files);require(actual==expected_tree,f'Git tree mismatch {actual}')
            if extract is not None:
                dest=pathlib.Path(extract);require(dest.parent.resolve(strict=True)==dest.parent.absolute() and not dest.exists(),'choose new real destination');dest.mkdir(mode=0o700)
                for i,rel,gm in members:
                    target=dest.joinpath(*safe_parts(rel));target.parent.mkdir(parents=True,exist_ok=True,mode=0o700)
                    with target.open('xb') as out,z.open(i) as stream:
                        for b in iter(lambda:stream.read(1<<20),b''):out.write(b)
                    target.chmod(0o755 if gm==b'100755' else 0o644)
                require(verify_directory(dest)==expected_tree,'extracted bytes/mode differ')
    return {'commit':commit,'tree_sha':actual,'archive_sha256':expected_sha,'tracked_files':len(files),'scope':'verified GitHub source ZIP, not Git checkout or signature'}

def verify_directory(root):
    root=pathlib.Path(root);require(root.is_dir() and not root.is_symlink(),'invalid source root')
    files={};total=0
    for p in sorted(root.rglob('*')):
        require(not p.is_symlink(),'symlink in snapshot')
        if p.is_dir():continue
        st=p.stat();require(stat.S_ISREG(st.st_mode) and st.st_nlink==1 and st.st_size<=MAX_MEMBER,'invalid snapshot file')
        rel=p.relative_to(root).as_posix();safe_parts(rel);total+=st.st_size;require(total<=MAX_EXPANDED and len(files)<MAX_ENTRIES,'snapshot size count limit')
        h=hashlib.sha1(b'blob '+str(st.st_size).encode()+b'\0')
        with p.open('rb') as f:
            for b in iter(lambda:f.read(1<<20),b''):h.update(b)
        mode=b'100755' if st.st_mode&0o111 else b'100644';files[rel]=(mode,h.digest())
    return root_tree(files)

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('archive');p.add_argument('--commit',required=True);p.add_argument('--tree',required=True);p.add_argument('--sha256',required=True);p.add_argument('--extract',type=pathlib.Path);a=p.parse_args()
    try:print(json.dumps(verify(a.archive,a.commit,a.tree,a.sha256,a.extract),indent=2))
    except (ValueError,OSError,zipfile.BadZipFile) as e:p.exit(1,f'Source snapshot denied: {e}\n')

if __name__=='__main__':main()
