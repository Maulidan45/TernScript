//! Operator-only private bearer file. Linux anchored no-follow traversal.
//! Secret bytes never enter TernScript or contract metadata.
#[cfg(unix)]
use std::{
    ffi::CString,
    fs::{self, File},
    io::{self, Read},
    os::fd::{AsRawFd, FromRawFd},
    os::unix::{ffi::OsStrExt, fs::MetadataExt},
    path::{Component, Path},
};
#[cfg(windows)]
use std::{io, path::Path};
use subtle::ConstantTimeEq;
const TOKEN: usize = 64;
#[cfg(unix)]
const DIR: i32 = libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;
#[cfg(unix)]
const FILE: i32 = libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK;
fn invalid() -> io::Error {
    io::Error::other("invalid operator private file")
}
#[cfg(unix)]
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
#[cfg(unix)]
pub(super) fn read_private_file(path: &Path, max: usize) -> io::Result<Vec<u8>> {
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
    let mut raw = Vec::with_capacity(m.len() as usize);
    f.take(max as u64 + 1)
        .read_to_end(&mut raw)
        .map_err(|_| invalid())?;
    if raw.len() > max || raw.len() != m.len() as usize {
        return Err(invalid());
    }
    Ok(raw)
}
#[cfg(windows)]
pub(super) fn read_private_file(path: &Path, max: usize) -> io::Result<Vec<u8>> {
    tern_win_private::read_private_file(path, max).map_err(|_| invalid())
}
pub(super) struct Bearer([u8; TOKEN]);
impl Drop for Bearer {
    fn drop(&mut self) {
        use zeroize::Zeroize;
        self.0.zeroize();
    }
}
impl Bearer {
    pub(super) fn load_env() -> io::Result<Self> {
        let path = std::env::var_os("TERN_HTTP_BEARER_FILE").ok_or_else(invalid)?;
        let raw = zeroize::Zeroizing::new(read_private_file(Path::new(&path), TOKEN + 1)?);
        if !(raw.len() == TOKEN || (raw.len() == TOKEN + 1 && raw[TOKEN] == b'\n'))
            || !raw[..TOKEN]
                .iter()
                .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
        {
            return Err(invalid());
        }
        let mut value = [0; TOKEN];
        value.copy_from_slice(&raw[..TOKEN]);
        Ok(Self(value))
    }
    pub(super) fn matches(&self, header: Option<&str>) -> bool {
        let Some((scheme, value)) = header.and_then(|h| h.split_once(' ')) else {
            return false;
        };
        if !scheme.eq_ignore_ascii_case("Bearer") || value.len() != TOKEN {
            return false;
        }
        // Vetted constant-time comparison of fixed-length secret content;
        // syntax and public length are checked separately.
        bool::from(self.0.ct_eq(value.as_bytes()))
    }
}

#[derive(Clone, Copy)]
pub(super) struct Principal {
    pub id: i64,
    pub slot: usize,
    pub mask: u16,
}
struct User {
    id: i64,
    bearer: Bearer,
    mask: u16,
}
pub(super) struct Users {
    users: Vec<User>,
    routes: Vec<String>,
}
impl Users {
    pub(super) fn load_env(routes: Vec<String>) -> io::Result<Self> {
        let path = std::env::var_os("TERN_HTTP_USERS_FILE").ok_or_else(invalid)?;
        let raw = zeroize::Zeroizing::new(read_private_file(Path::new(&path), 160 * 1024)?);
        Self::parse(&raw, routes)
    }
    // Canonical file: positive distinct user id, 64 lowercase hex chars,
    // exact comma-separated METHOD:/prefix scopes ("-" = health only).
    fn parse(raw: &[u8], routes: Vec<String>) -> io::Result<Self> {
        let text = std::str::from_utf8(raw).map_err(|_| invalid())?;
        let text = text.strip_suffix('\n').unwrap_or(text);
        if text.is_empty() || routes.is_empty() || routes.len() > 16 {
            return Err(invalid());
        }
        let mut users: Vec<User> = Vec::new();
        for line in text.split('\n') {
            let mut parts = line.split(' ');
            let id = parts.next().ok_or_else(invalid)?;
            let token = parts.next().ok_or_else(invalid)?;
            let scopes = parts.next().ok_or_else(invalid)?;
            if parts.next().is_some()
                || users.len() >= 64
                || id.is_empty()
                || id.starts_with('0')
                || !id.bytes().all(|b| b.is_ascii_digit())
                || token.len() != TOKEN
                || !token
                    .bytes()
                    .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
            {
                return Err(invalid());
            }
            let id = id
                .parse::<i64>()
                .ok()
                .filter(|n| *n > 0)
                .ok_or_else(invalid)?;
            if users
                .iter()
                .any(|u| u.id == id || bool::from(u.bearer.0.ct_eq(token.as_bytes())))
            {
                return Err(invalid());
            }
            let mut mask = 0u16;
            if scopes != "-" {
                for scope in scopes.split(',') {
                    let i = routes.iter().position(|r| r == scope).ok_or_else(invalid)?;
                    let bit = 1u16 << i;
                    if mask & bit != 0 {
                        return Err(invalid());
                    }
                    mask |= bit;
                }
            }
            let mut value = [0; TOKEN];
            value.copy_from_slice(token.as_bytes());
            users.push(User {
                id,
                bearer: Bearer(value),
                mask,
            });
        }
        Ok(Self { users, routes })
    }
    pub(super) fn len(&self) -> usize {
        self.users.len()
    }
    pub(super) fn authenticate(&self, header: Option<&str>) -> Option<Principal> {
        use subtle::{Choice, ConditionallySelectable};
        let (scheme, value) = header.and_then(|h| h.split_once(' '))?;
        if !scheme.eq_ignore_ascii_case("Bearer") || value.len() != TOKEN {
            return None;
        }
        // Inspect every entry, regardless of match position. Lookup only after
        // all comparisons; the number of configured users is not secret.
        let mut slot = 0u64;
        let mut found = Choice::from(0);
        for (i, user) in self.users.iter().enumerate() {
            let matches = user.bearer.0.ct_eq(value.as_bytes());
            slot = u64::conditional_select(&slot, &(i as u64), matches);
            found |= matches;
        }
        if !bool::from(found) {
            return None;
        }
        let slot = slot as usize;
        let user = &self.users[slot];
        Some(Principal {
            id: user.id,
            slot,
            mask: user.mask,
        })
    }
    // Reject a known disallowed method/prefix before consuming the body.
    // Unknown endpoints and malformed IDs are still checked by the router.
    pub(super) fn may_access(&self, p: Principal, method: &str, target: &str) -> bool {
        let Some((prefix, _)) = target.rsplit_once('/') else {
            return true;
        };
        let index = self.routes.iter().position(|s| {
            s.split_once(':')
                .is_some_and(|(m, path)| m == method && path == prefix)
        });
        index.is_none_or(|i| p.mask & (1u16 << i) != 0)
    }
}

#[cfg(test)]
mod user_tests {
    use super::*;
    #[test]
    fn named_scopes_and_exact_principal() {
        let one = "1".repeat(64);
        let two = "2".repeat(64);
        let users = Users::parse(
            format!("1 {one} GET:/same\n9223372036854775807 {two} POST:/same\n").as_bytes(),
            vec!["POST:/same".into(), "GET:/same".into()],
        )
        .unwrap();
        let p = users.authenticate(Some(&format!("Bearer {one}"))).unwrap();
        assert_eq!((p.id, p.slot, p.mask), (1, 0, 2));
        assert!(users.may_access(p, "GET", "/same/4"));
        assert!(!users.may_access(p, "POST", "/same/4"));
        let p = users.authenticate(Some(&format!("BEARER {two}"))).unwrap();
        assert_eq!((p.id, p.slot, p.mask), (i64::MAX, 1, 1));
        assert!(!users.may_access(p, "GET", "/same/4"));
        assert!(users
            .authenticate(Some(&format!("Bearer {}", "3".repeat(64))))
            .is_none());
        assert!(users
            .authenticate(Some(&format!("Bearer  {two}")))
            .is_none());
        assert!(users.authenticate(None).is_none());
    }
}
