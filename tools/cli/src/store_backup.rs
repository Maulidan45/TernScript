//! Offline, lock-respecting TernDB snapshot backup and restore. No source SQL
//! execution, no overwrite, no live writer takeover, no raw secret output.
#[path = "../../../runtime/db/src/snapshot_format.rs"]
mod format;
use std::{
    ffi::CString,
    fs::{self, File},
    io::{self, Read, Write},
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::{ffi::OsStrExt, fs::MetadataExt},
    },
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
const DIR_FLAGS: i32 = libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;
const FILE_FLAGS: i32 = libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK;
static NEXT: AtomicU64 = AtomicU64::new(0);
fn err(s: &str) -> io::Error {
    io::Error::other(s)
}
fn n(s: &[u8]) -> io::Result<CString> {
    CString::new(s).map_err(|_| err("invalid snapshot path"))
}
fn open(dir: i32, name: &[u8], flags: i32, mode: libc::mode_t) -> io::Result<File> {
    let name = n(name)?;
    let fd = unsafe { libc::openat(dir, name.as_ptr(), flags, mode) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { File::from_raw_fd(fd) })
}
fn absolute(p: &Path) -> io::Result<PathBuf> {
    let input = if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir()?.join(p)
    };
    let mut result = PathBuf::from("/");
    for c in input.components() {
        match c {
            Component::RootDir | Component::CurDir => {}
            Component::Normal(n) => result.push(n),
            _ => return Err(err("parent or prefix path denied")),
        }
    }
    Ok(result)
}
fn directory(path: &Path) -> io::Result<File> {
    let path = absolute(path)?;
    if path == Path::new("/") || fs::canonicalize(&path)? != path {
        return Err(err("directory must be real and private"));
    }
    let mut fd = open(libc::AT_FDCWD, b"/", DIR_FLAGS, 0)?;
    for c in path.components() {
        if let Component::Normal(part) = c {
            fd = open(fd.as_raw_fd(), part.as_bytes(), DIR_FLAGS, 0)?;
        }
    }
    let m = fd.metadata()?;
    if !m.is_dir() || m.uid() != unsafe { libc::geteuid() } || m.mode() & 0o7777 != 0o700 {
        return Err(err("directory must be owned with mode 0700"));
    }
    Ok(fd)
}
fn owned(f: &File) -> io::Result<fs::Metadata> {
    let m = f.metadata()?;
    if !m.is_file()
        || m.nlink() != 1
        || m.uid() != unsafe { libc::geteuid() }
        || m.mode() & 0o7777 != 0o600
    {
        return Err(err("snapshot or lock must be owned regular mode 0600"));
    }
    Ok(m)
}
fn lock(dir: &File, name: &str, exclusive: bool) -> io::Result<File> {
    let f = open(
        dir.as_raw_fd(),
        format!("{name}.lock").as_bytes(),
        FILE_FLAGS | libc::O_RDWR | libc::O_CREAT,
        0o600,
    )?;
    owned(&f)?;
    let mode = if exclusive {
        libc::LOCK_EX
    } else {
        libc::LOCK_SH
    };
    if unsafe { libc::flock(f.as_raw_fd(), mode | libc::LOCK_NB) } != 0 {
        return Err(err(
            "database store is active; stop the application before backup or restore",
        ));
    }
    Ok(f)
}
fn read(dir: &File, name: &[u8]) -> io::Result<Vec<u8>> {
    let f = open(dir.as_raw_fd(), name, FILE_FLAGS | libc::O_RDONLY, 0)?;
    let before = owned(&f)?;
    let max = (format::MAX_DB + format::HEADER) as u64;
    if before.len() > max {
        return Err(err("snapshot exceeds size budget"));
    }
    let mut data = Vec::new();
    (&f).take(max + 1).read_to_end(&mut data)?;
    let after = owned(&f)?;
    if data.len() as u64 != before.len()
        || before.len() != after.len()
        || before.mtime() != after.mtime()
        || before.mtime_nsec() != after.mtime_nsec()
        || before.ctime() != after.ctime()
        || before.ctime_nsec() != after.ctime_nsec()
    {
        return Err(err("snapshot changed during read"));
    }
    format::decode(&data)?;
    Ok(data)
}
fn publish(dir: &File, name: &[u8], data: &[u8]) -> io::Result<()> {
    format::decode(data)?;
    let temp = format!(
        ".tern-snapshot.{}.{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    let tmp = n(temp.as_bytes())?;
    let dst = n(name)?;
    let fd = dir.as_raw_fd();
    let mut f = open(
        fd,
        temp.as_bytes(),
        FILE_FLAGS | libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL,
        0o600,
    )?;
    let result = (|| {
        owned(&f)?;
        f.write_all(data)?;
        f.sync_all()?;
        if unsafe { libc::renameat2(fd, tmp.as_ptr(), fd, dst.as_ptr(), libc::RENAME_NOREPLACE) }
            != 0
        {
            return Err(err("snapshot destination already exists or cannot publish"));
        }
        dir.sync_all()?;
        Ok(())
    })();
    if result.is_err() {
        unsafe {
            libc::unlinkat(fd, tmp.as_ptr(), 0);
        }
    }
    result
}
fn file(p: &Path) -> io::Result<(File, Vec<u8>)> {
    let path = absolute(p)?;
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| tern_compiler::effects::valid_file_name(s))
        .ok_or_else(|| err("snapshot must have simple ASCII filename"))?;
    Ok((
        directory(
            path.parent()
                .ok_or_else(|| err("missing snapshot parent"))?,
        )?,
        name.as_bytes().to_vec(),
    ))
}
pub fn run(mut args: impl Iterator<Item = String>) -> io::Result<()> {
    let action=args.next().ok_or_else(||err("usage: ternscript db backup NAME --from DIR -o NEW_FILE | restore NAME --from FILE --to DIR"))?;
    let name = args
        .next()
        .filter(|s| tern_compiler::effects::valid_store(s))
        .ok_or_else(|| err("invalid logical database store name"))?;
    let mut from = None;
    let mut to = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--from" if from.is_none() => {
                from = Some(PathBuf::from(
                    args.next().ok_or_else(|| err("missing source"))?,
                ))
            }
            "-o" if action == "backup" && to.is_none() => {
                to = Some(PathBuf::from(
                    args.next().ok_or_else(|| err("missing backup output"))?,
                ))
            }
            "--to" if action == "restore" && to.is_none() => {
                to = Some(PathBuf::from(
                    args.next()
                        .ok_or_else(|| err("missing restore directory"))?,
                ))
            }
            _ => return Err(err("invalid db snapshot options")),
        }
    }
    let from = from.ok_or_else(|| err("missing --from"))?;
    let to = to.ok_or_else(|| err("missing destination"))?;
    let store = format!("{name}.terndb");
    match action.as_str() {
        "backup" => {
            let dir = directory(&from)?;
            let _lock = lock(&dir, &name, false)?;
            let data = read(&dir, store.as_bytes())?;
            let (dst, filename) = file(&to)?;
            publish(&dst, &filename, &data)?;
            println!(
                "Backup snapshot SHA256 and format verified: {} bytes",
                data.len()
            );
        }
        "restore" => {
            let (src, filename) = file(&from)?;
            let data = read(&src, &filename)?;
            let dir = directory(&to)?;
            let _lock = lock(&dir, &name, true)?;
            publish(&dir, store.as_bytes(), &data)?;
            println!("Restored snapshot SHA256 and format verified: {} bytes; SQLite integrity is checked when opened", data.len());
        }
        _ => return Err(err("db action must be backup or restore")),
    }
    Ok(())
}
