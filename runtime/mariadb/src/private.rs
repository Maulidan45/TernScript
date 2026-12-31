//! Linux anchored private credentials, same policy as PostgreSQL.
use super::{BAD, R};
use std::{
    ffi::{c_int, CString},
    fs::{self, File},
    os::fd::{AsRawFd, FromRawFd},
    os::unix::{ffi::OsStrExt, fs::MetadataExt},
    path::{Component, Path},
};
pub(super) fn identifier(s: &str) -> bool {
    s.len() <= 63
        && s.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
pub(super) fn env(key: &str) -> R<String> {
    std::env::var(key).map_err(|_| BAD)
}
fn open_at(dir: c_int, n: &[u8], flags: c_int) -> R<File> {
    let n = CString::new(n).map_err(|_| BAD)?;
    let fd = unsafe { libc::openat(dir, n.as_ptr(), flags | libc::O_CLOEXEC | libc::O_NOFOLLOW) };
    if fd < 0 {
        Err(BAD)
    } else {
        Ok(unsafe { File::from_raw_fd(fd) })
    }
}
pub(super) fn private_file(key: &str, max: u64) -> R<File> {
    let name = env(key)?;
    let path = Path::new(&name);
    if name.len() > 4096 || !path.is_absolute() || fs::canonicalize(path).map_err(|_| BAD)? != path
    {
        return Err(BAD);
    }
    let parent = path.parent().filter(|p| *p != Path::new("/")).ok_or(BAD)?;
    let flags = libc::O_RDONLY | libc::O_DIRECTORY;
    let mut dir = open_at(libc::AT_FDCWD, b"/", flags)?;
    for c in parent.components() {
        match c {
            Component::RootDir => {}
            Component::Normal(n) => dir = open_at(dir.as_raw_fd(), n.as_bytes(), flags)?,
            _ => return Err(BAD),
        }
    }
    let uid = unsafe { libc::geteuid() };
    let m = dir.metadata().map_err(|_| BAD)?;
    if !m.is_dir() || m.uid() != uid || m.mode() & 0o7777 != 0o700 {
        return Err(BAD);
    }
    let f = open_at(
        dir.as_raw_fd(),
        path.file_name().ok_or(BAD)?.as_bytes(),
        libc::O_RDONLY | libc::O_NONBLOCK,
    )?;
    let m = f.metadata().map_err(|_| BAD)?;
    if !m.is_file()
        || m.uid() != uid
        || m.nlink() != 1
        || m.mode() & 0o7777 != 0o600
        || m.len() == 0
        || m.len() > max
    {
        return Err(BAD);
    }
    Ok(f)
}
