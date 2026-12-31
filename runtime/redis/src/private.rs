//! Operator-only private credential files. Linux anchored no-follow traversal.
//! Secret bytes never enter TernScript or contract metadata.
use std::{
    ffi::CString,
    fs::{self, File},
    io::{self, Read},
    os::fd::{AsRawFd, FromRawFd},
    os::unix::{ffi::OsStrExt, fs::MetadataExt},
    path::{Component, Path},
};
const DIR: i32 = libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;
const FILE: i32 = libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK;
fn invalid() -> io::Error {
    io::Error::other("invalid operator private file")
}
fn open_at(dir: i32, name: &[u8], flags: i32) -> io::Result<File> {
    let name = CString::new(name).map_err(|_| invalid())?;
    // SAFETY: NUL-terminated component, directory fd valid or AT_FDCWD.
    let fd = unsafe { libc::openat(dir, name.as_ptr(), flags) };
    if fd < 0 {
        return Err(invalid());
    }
    Ok(unsafe { File::from_raw_fd(fd) })
}
/// All operator credential material must use the same bounded, anchored file policy.
pub(super) fn read_private_file(
    path: &Path,
    max: usize,
) -> io::Result<zeroize::Zeroizing<Vec<u8>>> {
    if !path.is_absolute() || fs::canonicalize(path).map_err(|_| invalid())? != path {
        return Err(invalid());
    }
    let parent = path
        .parent()
        .filter(|p| *p != Path::new("/"))
        .ok_or_else(invalid)?;
    let name = path.file_name().ok_or_else(invalid)?;
    let mut dir = open_at(libc::AT_FDCWD, b"/", DIR)?;
    for component in parent.components() {
        match component {
            Component::RootDir => {}
            Component::Normal(name) => dir = open_at(dir.as_raw_fd(), name.as_bytes(), DIR)?,
            _ => return Err(invalid()),
        }
    }
    let uid = unsafe { libc::geteuid() };
    let m = dir.metadata().map_err(|_| invalid())?;
    if !m.is_dir() || m.uid() != uid || m.mode() & 0o7777 != 0o700 {
        return Err(invalid());
    }
    let f = open_at(dir.as_raw_fd(), name.as_bytes(), FILE)?;
    let m = f.metadata().map_err(|_| invalid())?;
    if !m.is_file()
        || m.uid() != uid
        || m.nlink() != 1
        || m.mode() & 0o7777 != 0o600
        || m.len() == 0
        || m.len() > max as u64
    {
        return Err(invalid());
    }
    let mut raw = zeroize::Zeroizing::new(Vec::with_capacity(max + 1));
    f.take(max as u64 + 1)
        .read_to_end(&mut raw)
        .map_err(|_| invalid())?;
    if raw.len() > max || raw.len() != m.len() as usize {
        return Err(invalid());
    }
    Ok(raw)
}
