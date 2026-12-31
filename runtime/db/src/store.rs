//! Linux private-directory snapshot capability. SQLite only touches memory;
//! file reads and atomic writes use an anchored directory descriptor.
use sha2::{Digest, Sha256};
use std::{
    ffi::CString,
    fs::{self, File},
    io::{self, Read, Write},
    os::fd::{AsRawFd, FromRawFd},
    os::unix::{ffi::OsStrExt, fs::MetadataExt},
    path::{Component, Path},
    sync::atomic::{AtomicU64, Ordering},
};
#[path = "snapshot_format.rs"]
mod snapshot_format;
pub use snapshot_format::MAX_DB;
use snapshot_format::{decode, validate_sqlite, HEADER, MAGIC};
static COUNTER: AtomicU64 = AtomicU64::new(0);
fn invalid() -> io::Error {
    io::Error::other("invalid or unsafe database store")
}
fn cstr(s: &[u8]) -> io::Result<CString> {
    CString::new(s).map_err(|_| invalid())
}
fn openat(dir: i32, name: &[u8], flags: i32, mode: libc::mode_t) -> io::Result<File> {
    let n = cstr(name)?;
    // SAFETY: NUL-terminated name, owned directory fd or AT_FDCWD, Linux openat flags.
    let fd = unsafe { libc::openat(dir, n.as_ptr(), flags, mode) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { File::from_raw_fd(fd) })
}
const DIR_FLAGS: i32 = libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;
const FILE_FLAGS: i32 = libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK;
fn owned_file(f: &File) -> io::Result<fs::Metadata> {
    let m = f.metadata()?;
    if !m.is_file()
        || m.nlink() != 1
        || m.uid() != unsafe { libc::geteuid() }
        || m.mode() & 0o7777 != 0o600
    {
        return Err(invalid());
    }
    Ok(m)
}
fn directory(path: &Path) -> io::Result<File> {
    if !path.is_absolute() || path == Path::new("/") || fs::canonicalize(path)? != path {
        return Err(invalid());
    }
    let mut dir = openat(libc::AT_FDCWD, b"/", DIR_FLAGS, 0)?;
    for c in path.components() {
        match c {
            Component::RootDir => {}
            Component::Normal(n) => dir = openat(dir.as_raw_fd(), n.as_bytes(), DIR_FLAGS, 0)?,
            _ => return Err(invalid()),
        }
    }
    let m = dir.metadata()?;
    if !m.is_dir() || m.uid() != unsafe { libc::geteuid() } || m.mode() & 0o7777 != 0o700 {
        return Err(invalid());
    }
    Ok(dir)
}
pub fn valid_name(n: &str) -> bool {
    !n.is_empty()
        && n.len() <= 64
        && n.as_bytes()[0].is_ascii_alphabetic()
        && n.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}
pub struct Store {
    pub name: String,
    dir: File,
    _lock: File,
    file: String,
    identity: Option<(u64, u64)>,
}
impl Store {
    pub fn open(name: &str) -> io::Result<(Self, Option<Vec<u8>>)> {
        if !valid_name(name) || std::env::var("TERN_ALLOW_DB_STORE").as_deref() != Ok(name) {
            return Err(invalid());
        }
        let path = std::env::var_os("TERN_DB_STORE_DIR").ok_or_else(invalid)?;
        let dir = directory(Path::new(&path))?;
        let lock = openat(
            dir.as_raw_fd(),
            format!("{name}.lock").as_bytes(),
            FILE_FLAGS | libc::O_RDWR | libc::O_CREAT,
            0o600,
        )?;
        owned_file(&lock)?;
        if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            return Err(invalid());
        }
        let file = format!("{name}.terndb");
        let (identity, body) = match openat(
            dir.as_raw_fd(),
            file.as_bytes(),
            FILE_FLAGS | libc::O_RDONLY,
            0,
        ) {
            Ok(mut f) => {
                let m = owned_file(&f)?;
                if m.len() as usize > MAX_DB + HEADER || m.len() < (HEADER + 4096) as u64 {
                    return Err(invalid());
                }
                let mut bytes = Vec::new();
                (&mut f)
                    .take((MAX_DB + HEADER + 1) as u64)
                    .read_to_end(&mut bytes)?;
                if bytes.len() != m.len() as usize {
                    return Err(invalid());
                }
                let body = decode(&bytes)?.to_vec();
                (Some((m.dev(), m.ino())), Some(body))
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => (None, None),
            Err(e) => return Err(e),
        };
        Ok((
            Self {
                name: name.into(),
                dir,
                _lock: lock,
                file,
                identity,
            },
            body,
        ))
    }
    fn current(&self) -> io::Result<Option<(u64, u64)>> {
        match openat(
            self.dir.as_raw_fd(),
            self.file.as_bytes(),
            FILE_FLAGS | libc::O_RDONLY,
            0,
        ) {
            Ok(f) => {
                let m = owned_file(&f)?;
                Ok(Some((m.dev(), m.ino())))
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }
    pub fn save(&mut self, body: &[u8]) -> io::Result<()> {
        validate_sqlite(body)?;
        if self.current()? != self.identity {
            return Err(invalid());
        }
        let tmp = format!(
            ".{}.tmp.{}.{}",
            self.name,
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        );
        let tmp_n = cstr(tmp.as_bytes())?;
        let final_n = cstr(self.file.as_bytes())?;
        let fd = self.dir.as_raw_fd();
        let mut f = openat(
            fd,
            tmp.as_bytes(),
            FILE_FLAGS | libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL,
            0o600,
        )?;
        let result = (|| {
            owned_file(&f)?;
            f.write_all(MAGIC)?;
            f.write_all(&Sha256::digest(body))?;
            f.write_all(body)?;
            f.sync_all()?;
            if self.current()? != self.identity {
                return Err(invalid());
            }
            let flags = if self.identity.is_none() {
                libc::RENAME_NOREPLACE
            } else {
                0
            };
            // SAFETY: directory stays open, names are NUL-terminated private entries.
            if unsafe { libc::renameat2(fd, tmp_n.as_ptr(), fd, final_n.as_ptr(), flags) } != 0 {
                return Err(io::Error::last_os_error());
            }
            let m = owned_file(&f)?;
            self.identity = Some((m.dev(), m.ino()));
            self.dir.sync_all()?;
            Ok(())
        })();
        if result.is_err() {
            unsafe {
                libc::unlinkat(fd, tmp_n.as_ptr(), 0);
            }
        }
        result
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn format_and_integrity() {
        let mut body = vec![0u8; 4096];
        body[..16].copy_from_slice(b"SQLite format 3\0");
        body[16..18].copy_from_slice(&4096u16.to_be_bytes());
        body[18] = 1;
        body[19] = 1;
        body[20..24].copy_from_slice(&[0, 64, 32, 32]);
        body[28..32].copy_from_slice(&1u32.to_be_bytes());
        body[44..48].copy_from_slice(&4u32.to_be_bytes());
        body[56..60].copy_from_slice(&1u32.to_be_bytes());
        body[100] = 0x0d;
        body[105..107].copy_from_slice(&4096u16.to_be_bytes());
        let mut raw = MAGIC.to_vec();
        raw.extend_from_slice(&Sha256::digest(&body));
        raw.extend_from_slice(&body);
        assert_eq!(decode(&raw).unwrap(), body);
        for (offset, bad) in [(100, 0xff), (31, 2), (21, 63), (107, 61)] {
            let mut altered = body.clone();
            altered[offset] = bad;
            let mut resealed = MAGIC.to_vec();
            resealed.extend_from_slice(&Sha256::digest(&altered));
            resealed.extend_from_slice(&altered);
            assert!(decode(&resealed).is_err());
        }
        raw[100] ^= 1;
        assert!(decode(&raw).is_err());
        assert!(!valid_name("../bad"));
    }
}
