//! Native bounded text file input. Separate compile-time literal and runtime
//! operator grants; anchored directory traversal and no application write API.
use std::{
    collections::BTreeSet,
    ffi::{c_char, CStr, CString},
    fs::{self, File},
    io::{self, Read},
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::{ffi::OsStrExt, fs::MetadataExt},
    },
    path::{Component, Path},
};
const MAX: usize = 64 * 1024;
const DIR: i32 = libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;
const FILE: i32 = libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK;
fn invalid() -> io::Error {
    io::Error::other("file input denied or invalid")
}
fn basename(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name.as_bytes()[0].is_ascii_alphanumeric()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}
fn permitted(list: &str, name: &str) -> bool {
    if list.len() > 16 * 65 - 1 || !basename(name) {
        return false;
    }
    let mut names = BTreeSet::new();
    for item in list.split(',') {
        if !basename(item) || !names.insert(item) || names.len() > 16 {
            return false;
        }
    }
    names.contains(name)
}
fn open_at(dir: i32, name: &[u8], flags: i32) -> io::Result<File> {
    let name = CString::new(name).map_err(|_| invalid())?;
    // SAFETY: valid NUL-terminated component, read-only flags, live fd or AT_FDCWD.
    let fd = unsafe { libc::openat(dir, name.as_ptr(), flags) };
    if fd < 0 {
        return Err(invalid());
    }
    Ok(unsafe { File::from_raw_fd(fd) })
}
fn read_private(root: &Path, name: &str) -> io::Result<String> {
    if !basename(name)
        || !root.is_absolute()
        || root == Path::new("/")
        || root.as_os_str().as_bytes().len() > 4096
        || fs::canonicalize(root).map_err(|_| invalid())?.as_os_str() != root.as_os_str()
    {
        return Err(invalid());
    }
    let mut dir = open_at(libc::AT_FDCWD, b"/", DIR)?;
    for component in root.components() {
        match component {
            Component::RootDir => {}
            Component::Normal(name) => dir = open_at(dir.as_raw_fd(), name.as_bytes(), DIR)?,
            _ => return Err(invalid()),
        }
    }
    let uid = unsafe { libc::geteuid() };
    let m = dir.metadata()?;
    if !m.is_dir() || m.uid() != uid || m.mode() & 0o7777 != 0o700 {
        return Err(invalid());
    }
    let file = open_at(dir.as_raw_fd(), name.as_bytes(), FILE)?;
    let before = file.metadata()?;
    if !before.is_file()
        || before.uid() != uid
        || before.nlink() != 1
        || before.mode() & 0o7777 != 0o600
        || before.len() > MAX as u64
    {
        return Err(invalid());
    }
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(before.len() as usize)
        .map_err(|_| invalid())?;
    (&file).take(MAX as u64 + 1).read_to_end(&mut bytes)?;
    let after = file.metadata()?;
    if bytes.len() > MAX
        || bytes.len() as u64 != before.len()
        || before.len() != after.len()
        || before.mtime() != after.mtime()
        || before.mtime_nsec() != after.mtime_nsec()
        || before.ctime() != after.ctime()
        || before.ctime_nsec() != after.ctime_nsec()
        || after.nlink() != 1
        || after.mode() & 0o7777 != 0o600
        || bytes.contains(&0)
    {
        return Err(invalid());
    }
    String::from_utf8(bytes).map_err(|_| invalid())
}
pub(super) fn read_granted(name: &str) -> io::Result<String> {
    let list = std::env::var("TERN_ALLOW_FS_READ").map_err(|_| invalid())?;
    if !permitted(&list, name) {
        return Err(invalid());
    }
    let root = std::env::var_os("TERN_FS_READ_DIR").ok_or_else(invalid)?;
    read_private(Path::new(&root), name)
}
/// # Safety
/// name is a compiler-provided static NUL-terminated UTF-8 basename.
/// Runtime independently checks operator authorization and file policy.
#[no_mangle]
pub unsafe extern "C" fn tern_fs_read_text(name: *const c_char) -> i64 {
    let result = if name.is_null() {
        Err(invalid())
    } else {
        unsafe { CStr::from_ptr(name) }
            .to_str()
            .map_err(|_| invalid())
            .and_then(read_granted)
    };
    match result {
        Ok(value) => super::import_owned(value),
        Err(_) => {
            eprintln!("TERN-R0503: file input denied or invalid");
            std::process::exit(77)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_grants() {
        assert!(permitted("a.txt,B-2_0", "B-2_0"));
        for list in [
            "",
            "a.txt,",
            " a.txt",
            "a.txt,a.txt",
            "../a.txt",
            "x/a.txt",
            ".a.txt",
            "a.txt,../b",
        ] {
            assert!(!permitted(list, "a.txt"), "{list}");
        }
        assert!(!permitted("a.txt", "A.txt"));
        assert!(!permitted(
            &(0..17)
                .map(|i| format!("a{i}"))
                .collect::<Vec<_>>()
                .join(","),
            "a0"
        ));
    }
}
