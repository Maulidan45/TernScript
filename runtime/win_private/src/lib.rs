//! Windows-only bounded operator credential file access. No caller-controlled
//! SQL, credential text or path is exposed to generated application code.
#![cfg(windows)]
use std::{
    ffi::{c_void, OsStr},
    fs::File,
    io::{self, Read},
    mem::{size_of, zeroed},
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        io::FromRawHandle,
    },
    path::{Component, Path, PathBuf, Prefix},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{
        CloseHandle, FreeLibrary, LocalFree, ERROR_INSUFFICIENT_BUFFER, HANDLE, HMODULE,
        INVALID_HANDLE_VALUE, PSID,
    },
    Security::{
        Authorization::{GetSecurityInfo, SE_FILE_OBJECT},
        EqualSid, GetAce, GetSecurityDescriptorControl, GetTokenInformation, IsValidSid, TokenUser,
        ACCESS_ALLOWED_ACE, ACE_HEADER, ACL, CONTAINER_INHERIT_ACE, DACL_SECURITY_INFORMATION,
        INHERITED_ACE, OBJECT_INHERIT_ACE, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR,
        SE_DACL_PROTECTED, TOKEN_QUERY, TOKEN_USER,
    },
    Storage::FileSystem::{
        CreateFileW, GetDriveTypeW, GetFileInformationByHandle, GetFileType,
        BY_HANDLE_FILE_INFORMATION, FILE_ALL_ACCESS, FILE_ATTRIBUTE_DIRECTORY,
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
        FILE_LIST_DIRECTORY, FILE_READ_ATTRIBUTES, FILE_READ_DATA, FILE_SHARE_READ, FILE_TYPE_DISK,
        OPEN_EXISTING, READ_CONTROL,
    },
    System::{
        LibraryLoader::{
            GetModuleFileNameW, GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        },
        Threading::{GetCurrentProcess, OpenProcessToken},
        WindowsProgramming::DRIVE_FIXED,
    },
};
fn invalid() -> io::Error {
    io::Error::other("invalid operator private Windows file")
}
fn denied(reason: &'static str) -> io::Error {
    io::Error::other(reason)
}
fn wide(s: &OsStr) -> io::Result<Vec<u16>> {
    let mut result: Vec<u16> = s.encode_wide().collect();
    if result.contains(&0) {
        return Err(invalid());
    }
    result.push(0);
    Ok(result)
}
struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
impl Handle {
    fn into_file(self) -> File {
        let own = self.0;
        std::mem::forget(self);
        // SAFETY: CreateFileW returned one owned disk handle, ownership transfers.
        unsafe { File::from_raw_handle(own as *mut c_void) }
    }
}
struct Local(*mut c_void);
impl Drop for Local {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                LocalFree(self.0);
            }
        }
    }
}
struct User {
    _buffer: Vec<usize>,
    sid: PSID,
}
impl User {
    fn current() -> io::Result<Self> {
        unsafe {
            let mut token = 0;
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                return Err(invalid());
            }
            let token = Handle(token);
            let mut bytes = 0;
            let ok = GetTokenInformation(token.0, TokenUser, null_mut(), 0, &mut bytes);
            if ok != 0
                || io::Error::last_os_error().raw_os_error()
                    != Some(ERROR_INSUFFICIENT_BUFFER as i32)
                || bytes < size_of::<TOKEN_USER>() as u32
                || bytes > 65536
            {
                return Err(invalid());
            }
            let mut buf = vec![0usize; (bytes as usize).div_ceil(size_of::<usize>())];
            if GetTokenInformation(
                token.0,
                TokenUser,
                buf.as_mut_ptr().cast(),
                bytes,
                &mut bytes,
            ) == 0
            {
                return Err(invalid());
            }
            let sid = (*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid;
            if sid.is_null() || IsValidSid(sid) == 0 {
                return Err(invalid());
            }
            Ok(Self { _buffer: buf, sid })
        }
    }
}
fn info(handle: HANDLE, dir: bool) -> io::Result<BY_HANDLE_FILE_INFORMATION> {
    unsafe {
        let mut i: BY_HANDLE_FILE_INFORMATION = zeroed();
        if GetFileType(handle) != FILE_TYPE_DISK
            || GetFileInformationByHandle(handle, &mut i) == 0
            || i.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
            || (i.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0) != dir
        {
            return Err(invalid());
        }
        if !dir && i.nNumberOfLinks != 1 {
            return Err(invalid());
        }
        Ok(i)
    }
}
fn open(path: &Path, dir: bool, private_check: bool) -> io::Result<Handle> {
    let path = wide(path.as_os_str())?;
    let access = FILE_READ_ATTRIBUTES
        | if dir {
            FILE_LIST_DIRECTORY
        } else {
            FILE_READ_DATA
        }
        | if private_check { READ_CONTROL } else { 0 };
    // Do not share writes or deletes while traversing/reading. Reject reparse
    // points themselves instead of following them, including directory nodes.
    let h = unsafe {
        CreateFileW(
            path.as_ptr(),
            access,
            FILE_SHARE_READ,
            null(),
            OPEN_EXISTING,
            FILE_FLAG_OPEN_REPARSE_POINT | if dir { FILE_FLAG_BACKUP_SEMANTICS } else { 0 },
            0,
        )
    };
    if h == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    let h = Handle(h);
    info(h.0, dir)?;
    Ok(h)
}
fn owner_only(handle: HANDLE, user: &User, dir: bool) -> io::Result<()> {
    unsafe {
        let mut owner = null_mut();
        let mut dacl: *mut ACL = null_mut();
        let mut desc: PSECURITY_DESCRIPTOR = null_mut();
        let r = GetSecurityInfo(
            handle,
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            &mut dacl,
            null_mut(),
            &mut desc,
        );
        let _free = Local(desc);
        if r != 0
            || desc.is_null()
            || owner.is_null()
            || dacl.is_null()
            || EqualSid(owner, user.sid) == 0
        {
            return Err(denied("private ACL owner/security descriptor mismatch"));
        }
        let mut control = 0;
        let mut revision = 0;
        if GetSecurityDescriptorControl(desc, &mut control, &mut revision) == 0
            || (dir && control & SE_DACL_PROTECTED == 0)
            || (*dacl).AceCount != 1
        {
            return Err(denied("private ACL must contain one owner-only ACE"));
        }
        let mut raw = null_mut();
        if GetAce(dacl, 0, &mut raw) == 0 || raw.is_null() {
            return Err(invalid());
        }
        let header = &*raw.cast::<ACE_HEADER>();
        if header.AceType != 0 || (header.AceSize as usize) < size_of::<ACCESS_ALLOWED_ACE>() {
            return Err(invalid());
        }
        let ace = &*raw.cast::<ACCESS_ALLOWED_ACE>();
        let flags = u32::from(ace.Header.AceFlags);
        let expected = if dir {
            OBJECT_INHERIT_ACE | CONTAINER_INHERIT_ACE
        } else {
            0
        };
        // An inherited file ACE is accepted only under the pinned protected
        // owner-only parent. No deny, object, inherited-only, or other principal.
        if (flags & !INHERITED_ACE) != expected
            || (dir && flags & INHERITED_ACE != 0)
            || ace.Mask != FILE_ALL_ACCESS
            || EqualSid((&ace.SidStart as *const u32).cast_mut().cast(), user.sid) == 0
        {
            return Err(denied(
                "private ACL ACE flags, rights, or identity mismatch",
            ));
        }
        Ok(())
    }
}
fn safe_name(s: &OsStr) -> bool {
    let Some(s) = s.to_str() else { return false };
    !s.is_empty()
        && !s.ends_with('.')
        && !s.ends_with(' ')
        && s.chars().all(|ch| {
            !ch.is_control() && !matches!(ch, ':' | '<' | '>' | '"' | '|' | '?' | '*' | '/' | '\\')
        })
}
/// Owns the credential file plus pinned root/ancestors until caller is done.
pub struct PinnedPrivate {
    pub file: File,
    _dirs: Vec<Handle>,
    pub path: PathBuf,
}
/// A private regular owner-only file on local NTFS-like fixed drive; reject
/// junctions, network paths, alternate streams, multiple hardlinks and aliases.
/// Ancestors remain pinned without write/delete sharing during use.
pub fn private_file(path: &Path, max: u64) -> io::Result<PinnedPrivate> {
    let user = User::current()?;
    let mut iter = path.components();
    let Some(Component::Prefix(prefix)) = iter.next() else {
        return Err(invalid());
    };
    if !matches!(prefix.kind(), Prefix::Disk(_)) {
        return Err(invalid());
    }
    if !matches!(iter.next(), Some(Component::RootDir)) {
        return Err(invalid());
    }
    let mut root = PathBuf::from(prefix.as_os_str());
    root.push(r"\");
    if unsafe { GetDriveTypeW(wide(root.as_os_str())?.as_ptr()) } != DRIVE_FIXED {
        return Err(invalid());
    }
    let parts: Vec<_> = iter.collect();
    if parts.len() < 2 || parts.len() > 64 {
        return Err(invalid());
    }
    let mut current = root;
    let mut dirs = vec![open(&current, true, false)
        .map_err(|e| io::Error::other(format!("drive root pin failed: {e}")))?];
    for (idx, component) in parts.iter().enumerate() {
        let Component::Normal(n) = component else {
            return Err(invalid());
        };
        if !safe_name(n) {
            return Err(invalid());
        }
        current.push(n);
        if idx + 1 < parts.len() {
            let last_dir = idx + 2 == parts.len();
            let h = open(&current, true, last_dir).map_err(|e| {
                io::Error::other(format!("ancestor pin failed at component {idx}: {e}"))
            })?;
            if last_dir {
                owner_only(h.0, &user, true)?
            }
            dirs.push(h);
        } else {
            // Reject lexical path aliases/dot segments, even if Windows would
            // normalize them to some existing object.
            if current.as_os_str() != path.as_os_str() {
                return Err(invalid());
            }
            let h = open(&current, false, true)
                .map_err(|e| io::Error::other(format!("file pin failed: {e}")))?;
            owner_only(h.0, &user, false)?;
            let i = info(h.0, false)?;
            let size = (u64::from(i.nFileSizeHigh) << 32) | u64::from(i.nFileSizeLow);
            if size == 0 || size > max {
                return Err(invalid());
            }
            return Ok(PinnedPrivate {
                file: h.into_file(),
                _dirs: dirs,
                path: current,
            });
        }
    }
    Err(invalid())
}
pub fn read_private_file(path: &Path, max: usize) -> io::Result<Vec<u8>> {
    let f = private_file(path, max as u64)?;
    let n = f.file.metadata()?.len();
    let mut raw = Vec::with_capacity(n as usize);
    (&f.file).take(max as u64 + 1).read_to_end(&mut raw)?;
    if raw.len() > max || raw.len() as u64 != n {
        return Err(invalid());
    }
    Ok(raw)
}

/// A module loaded explicitly from an operator-owned private directory. All
/// colocated DLLs are pinned before loading, and the OS searches only that
/// directory and System32 for implicit imports, never PATH or working directory.
/// This is not a sandbox for arbitrary third-party DLLs: use trusted drivers.
pub struct PrivateLibrary {
    module: HMODULE,
    _files: Vec<PinnedPrivate>,
}
impl Drop for PrivateLibrary {
    fn drop(&mut self) {
        unsafe {
            FreeLibrary(self.module);
        }
    }
}
impl PrivateLibrary {
    pub fn open(path: &Path, expected_name: &str) -> io::Result<Self> {
        if path.file_name().and_then(OsStr::to_str) != Some(expected_name)
            || !expected_name.ends_with(".dll")
        {
            return Err(invalid());
        }
        const MAX_DLL: u64 = 128 * 1024 * 1024;
        let mut files = vec![private_file(path, MAX_DLL)?];
        let parent = path.parent().ok_or_else(invalid)?;
        for entry in std::fs::read_dir(parent)? {
            let entry = entry?;
            let other = entry.path();
            if other == path {
                continue;
            }
            if other
                .extension()
                .and_then(OsStr::to_str)
                .is_some_and(|ext| ext.eq_ignore_ascii_case("dll"))
            {
                if files.len() >= 64 {
                    return Err(invalid());
                }
                files.push(private_file(&other, MAX_DLL)?);
            }
        }
        let module = unsafe {
            LoadLibraryExW(
                wide(path.as_os_str())?.as_ptr(),
                0,
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
        };
        if module == 0 {
            return Err(invalid());
        }
        let lib = Self {
            module,
            _files: files,
        };
        // Verify the actual loaded module path, not merely the requested name.
        // A module already loaded from an unexpected path is never accepted.
        let mut loaded = vec![0u16; 32768];
        let n = unsafe { GetModuleFileNameW(module, loaded.as_mut_ptr(), loaded.len() as u32) }
            as usize;
        if n == 0 || n >= loaded.len() {
            return Err(invalid());
        }
        let actual = std::path::PathBuf::from(std::ffi::OsString::from_wide(&loaded[..n]));
        let want = std::fs::canonicalize(path)?;
        if std::fs::canonicalize(actual)? != want {
            return Err(invalid());
        }
        Ok(lib)
    }
    /// # Safety
    /// Callers must use the official symbol's exact ABI and retain this module
    /// for as long as any returned function pointer is used.
    pub unsafe fn symbol(&self, name: &std::ffi::CStr) -> *mut c_void {
        unsafe { GetProcAddress(self.module, name.as_ptr().cast()) }
            .map_or(null_mut(), |p| p as *mut c_void)
    }
}

/// Durable store operations are separate from read-only credentials. The
/// trusted operator owns a protected directory; all ancestor handles deny
/// renaming/deletion and every opened regular entry has an owner-only ACL.
pub struct SnapshotDirectory {
    path: PathBuf,
    _dirs: Vec<Handle>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EntryIdentity(u64, [u8; 16]);
fn entry_identity(handle: HANDLE) -> io::Result<EntryIdentity> {
    use windows_sys::Win32::Storage::FileSystem::{
        FileIdInfo, GetFileInformationByHandleEx, FILE_ID_INFO,
    };
    info(handle, false)?;
    // Query the system's full file identifier (including volume), not the
    // older 64-bit identifier from BY_HANDLE_FILE_INFORMATION.
    let mut identity: FILE_ID_INFO = unsafe { zeroed() };
    if unsafe {
        GetFileInformationByHandleEx(
            handle,
            FileIdInfo,
            (&mut identity as *mut FILE_ID_INFO).cast(),
            size_of::<FILE_ID_INFO>() as u32,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(EntryIdentity(
        identity.VolumeSerialNumber,
        identity.FileId.Identifier,
    ))
}
fn normalized_handle_path(handle: HANDLE) -> io::Result<PathBuf> {
    use windows_sys::Win32::Storage::FileSystem::GetFinalPathNameByHandleW;
    let mut units = vec![0u16; 32768];
    let n = unsafe { GetFinalPathNameByHandleW(handle, units.as_mut_ptr(), units.len() as u32, 0) }
        as usize;
    if n == 0 {
        return Err(io::Error::last_os_error());
    }
    if n >= units.len() {
        return Err(invalid());
    }
    Ok(PathBuf::from(std::ffi::OsString::from_wide(&units[..n])))
}
fn verify_handle_name(handle: HANDLE, parent: &Path, name: &str) -> io::Result<()> {
    let actual = normalized_handle_path(handle)?;
    let expected = parent.join(name);
    if actual != expected {
        eprintln!(
            "TERN-SNAPSHOT: handle name differs (parent_match={}, basename_match={})",
            actual.parent() == expected.parent(),
            actual.file_name() == expected.file_name(),
        );
        return Err(invalid());
    }
    Ok(())
}
fn rename_on_handle(file: HANDLE, root: HANDLE, target: &[u16], replace: bool) -> io::Result<()> {
    use windows_sys::Win32::Storage::FileSystem::{
        FileRenameInfo, SetFileInformationByHandle, FILE_RENAME_INFO,
    };
    let n = target.len().checked_sub(1).ok_or_else(invalid)?;
    if n == 0 || target[n] != 0 || target[..n].contains(&0) {
        return Err(invalid());
    }
    // FileNameLength excludes the terminator. Allocate the complete struct
    // plus the complete UTF-16 string (including NUL) and alignment padding.
    let filename_bytes = n.checked_mul(size_of::<u16>()).ok_or_else(invalid)?;
    let allocation = size_of::<FILE_RENAME_INFO>()
        .checked_add(
            target
                .len()
                .checked_mul(size_of::<u16>())
                .ok_or_else(invalid)?,
        )
        .ok_or_else(invalid)?;
    let mut buffer = vec![0usize; allocation.div_ceil(size_of::<usize>())];
    let p = buffer.as_mut_ptr().cast::<FILE_RENAME_INFO>();
    unsafe {
        (*p).Anonymous.Flags = u32::from(replace);
        (*p).RootDirectory = root;
        (*p).FileNameLength = u32::try_from(filename_bytes).map_err(|_| invalid())?;
        std::ptr::copy_nonoverlapping(
            target.as_ptr(),
            buffer
                .as_mut_ptr()
                .cast::<u8>()
                .add(std::mem::offset_of!(FILE_RENAME_INFO, FileName))
                .cast::<u16>(),
            target.len(),
        );
        if SetFileInformationByHandle(
            file,
            FileRenameInfo,
            p.cast(),
            u32::try_from(allocation).map_err(|_| invalid())?,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}
fn explicit_file_security(user: &User) -> io::Result<Local> {
    use windows_sys::Win32::Security::Authorization::{
        ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
    };
    let mut raw = null_mut();
    if unsafe { ConvertSidToStringSidW(user.sid, &mut raw) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let _sid = Local(raw.cast());
    let mut n = 0;
    while n < 256 && unsafe { *raw.add(n) } != 0 {
        n += 1;
    }
    if n == 0 || n == 256 {
        return Err(invalid());
    }
    let sid = String::from_utf16(unsafe { std::slice::from_raw_parts(raw, n) })
        .map_err(io::Error::other)?;
    if !sid.starts_with("S-1-")
        || !sid
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'S' | b'-'))
    {
        return Err(invalid());
    }
    let sddl = wide(OsStr::new(&format!("O:{sid}D:P(A;;FA;;;{sid})")))?;
    let mut desc = null_mut();
    if unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            1,
            &mut desc,
            null_mut(),
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(Local(desc))
}
// Windows file indexing or an owner-held read handle can briefly prevent
// opening or replacing an otherwise valid snapshot. Fail closed for all
// other errors, and never repeat a rename after publication was observed.
fn snapshot_io<T>(stage: &'static str, result: io::Result<T>) -> io::Result<T> {
    result.inspect_err(|e| {
        eprintln!(
            "TERN-SNAPSHOT: {stage} failed (Win32={:?})",
            e.raw_os_error()
        );
    })
}
fn snapshot_retry<T>(
    stage: &'static str,
    allow_replace_access_denied: bool,
    mut operation: impl FnMut() -> io::Result<T>,
) -> io::Result<T> {
    const WAITS_MS: [u64; 5] = [10, 25, 50, 100, 200];
    for delay in WAITS_MS {
        match operation() {
            Ok(value) => return Ok(value),
            Err(e) => {
                // ERROR_SHARING_VIOLATION (32), ERROR_LOCK_VIOLATION (33).
                // Windows can also return ACCESS_DENIED (5) for a replacement
                // blocked by another open handle. Only retry that specific
                // operation, with its original pinned identity rechecked.
                let code = e.raw_os_error();
                if matches!(code, Some(32 | 33)) || (allow_replace_access_denied && code == Some(5))
                {
                    eprintln!("TERN-SNAPSHOT: {stage} contention (Win32={code:?}); bounded retry");
                    std::thread::sleep(std::time::Duration::from_millis(delay));
                } else {
                    return snapshot_io(stage, Err(e));
                }
            }
        }
    }
    snapshot_io(stage, operation())
}
impl SnapshotDirectory {
    /// NTFS only, no UNC/reparse or lexical ambiguity. No share-delete on
    /// pinned ancestors; share-write is needed for regular child creation.
    pub fn open(path: &Path) -> io::Result<Self> {
        use windows_sys::Win32::Storage::FileSystem::{
            GetVolumeInformationByHandleW, FILE_SHARE_WRITE, FILE_TRAVERSE,
        };
        let user = User::current()?;
        let mut iter = path.components();
        let Some(Component::Prefix(prefix)) = iter.next() else {
            return Err(invalid());
        };
        if !matches!(prefix.kind(), Prefix::Disk(_))
            || !matches!(iter.next(), Some(Component::RootDir))
        {
            return Err(invalid());
        }
        let mut current = PathBuf::from(prefix.as_os_str());
        current.push(r"\");
        if unsafe { GetDriveTypeW(wide(current.as_os_str())?.as_ptr()) } != DRIVE_FIXED {
            return Err(invalid());
        }
        let parts: Vec<_> = iter.collect();
        if parts.is_empty() || parts.len() > 64 {
            return Err(invalid());
        }
        let mut dirs = Vec::new();
        let pin = |path: &Path, last: bool| -> io::Result<Handle> {
            let p = wide(path.as_os_str())?;
            let raw = unsafe {
                CreateFileW(
                    p.as_ptr(),
                    FILE_READ_ATTRIBUTES
                        | FILE_LIST_DIRECTORY
                        | if last {
                            READ_CONTROL | FILE_TRAVERSE
                        } else {
                            0
                        },
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    null(),
                    OPEN_EXISTING,
                    FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
                    0,
                )
            };
            if raw == INVALID_HANDLE_VALUE {
                return Err(io::Error::last_os_error());
            }
            let h = Handle(raw);
            info(h.0, true)?;
            if last {
                owner_only(h.0, &user, true)?;
            }
            Ok(h)
        };
        dirs.push(pin(&current, false)?);
        for (i, c) in parts.iter().enumerate() {
            let Component::Normal(n) = c else {
                return Err(invalid());
            };
            if !safe_name(n) {
                return Err(invalid());
            }
            current.push(n);
            dirs.push(pin(&current, i + 1 == parts.len())?);
        }
        if current.as_os_str() != path.as_os_str() {
            return Err(invalid());
        }
        let mut fs = [0u16; 32];
        if unsafe {
            GetVolumeInformationByHandleW(
                dirs.last().ok_or_else(invalid)?.0,
                null_mut(),
                0,
                null_mut(),
                null_mut(),
                null_mut(),
                fs.as_mut_ptr(),
                fs.len() as u32,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        if fs[..5] != [78, 84, 70, 83, 0] {
            return Err(denied("durable snapshots require NTFS"));
        }
        Ok(Self {
            path: current,
            _dirs: dirs,
        })
    }
    fn path_for(&self, name: &str) -> io::Result<PathBuf> {
        if name.len() > 160 || !safe_name(OsStr::new(name)) || matches!(name, "." | "..") {
            return Err(invalid());
        }
        Ok(self.path.join(name))
    }
    /// Open existing/new lock with exclusive sharing; even a stale lock file
    /// must have the exact user-only ACL and no links.
    pub fn lock(&self, name: &str) -> io::Result<File> {
        use windows_sys::Win32::{
            Foundation::{GENERIC_READ, GENERIC_WRITE},
            Security::SECURITY_ATTRIBUTES,
            Storage::FileSystem::OPEN_ALWAYS,
        };
        let user = User::current()?;
        let security = explicit_file_security(&user)?;
        let sa = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: security.0,
            bInheritHandle: 0,
        };
        let p = wide(self.path_for(name)?.as_os_str())?;
        let raw = unsafe {
            CreateFileW(
                p.as_ptr(),
                GENERIC_READ | GENERIC_WRITE | READ_CONTROL,
                0,
                &sa,
                OPEN_ALWAYS,
                FILE_FLAG_OPEN_REPARSE_POINT,
                0,
            )
        };
        if raw == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        let h = Handle(raw);
        info(h.0, false)?;
        owner_only(h.0, &user, false)?;
        Ok(h.into_file())
    }
    /// Read-only exact snapshot entry (never follow a link).
    pub fn read(&self, name: &str) -> io::Result<Option<(File, EntryIdentity)>> {
        let user = User::current()?;
        match open(&self.path_for(name)?, false, true) {
            Ok(h) => {
                owner_only(h.0, &user, false)?;
                let id = entry_identity(h.0)?;
                Ok(Some((h.into_file(), id)))
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }
    fn current(&self, name: &str) -> io::Result<Option<EntryIdentity>> {
        Ok(self.read(name)?.map(|(_, id)| id))
    }
    // A previously committed entry may be briefly unavailable to an NTFS
    // name lookup. Never accept a new identity or treat missing as permission
    // to recreate an existing snapshot: only the exact expected ID passes.
    fn verify_current(
        &self,
        stage: &'static str,
        name: &str,
        expected: Option<EntryIdentity>,
    ) -> io::Result<()> {
        const WAITS_MS: [u64; 5] = [10, 25, 50, 100, 200];
        for (attempt, delay) in WAITS_MS.into_iter().chain([0]).enumerate() {
            match self.current(name) {
                Ok(actual) if actual == expected => return Ok(()),
                Ok(actual) => {
                    let state = match (expected, actual) {
                        (None, Some(_)) => "unexpected object",
                        (Some(_), None) => "expected object absent",
                        (Some(a), Some(b)) if a.0 != b.0 => "volume differs",
                        (Some(_), Some(_)) => "file ID differs",
                        _ => "identity mismatch",
                    };
                    if expected.is_none() || delay == 0 {
                        eprintln!("TERN-SNAPSHOT: {stage}: {state}; refusing");
                        return Err(invalid());
                    }
                    if attempt == 0 {
                        eprintln!("TERN-SNAPSHOT: {stage}: {state}; rechecking exact identity");
                    }
                }
                Err(e) if matches!(e.raw_os_error(), Some(32 | 33)) && delay != 0 => {
                    if attempt == 0 {
                        eprintln!("TERN-SNAPSHOT: {stage}: sharing contention; rechecking");
                    }
                }
                Err(e) => return snapshot_io(stage, Err(e)),
            }
            std::thread::sleep(std::time::Duration::from_millis(delay));
        }
        Err(invalid())
    }
    /// Write and flush an exclusive, new snapshot, then atomically rename the
    /// *same open file* to the pinned directory's final path. A missing
    /// previous entry is published without replacement. Never delete the
    /// final entry on an ambiguous error. Power-loss durability is a
    /// separate qualification, not implied by process-crash atomicity.
    pub fn publish(
        &self,
        name: &str,
        temp: &str,
        previous: Option<EntryIdentity>,
        bytes: &[u8],
    ) -> io::Result<EntryIdentity> {
        use std::{io::Write, os::windows::io::AsRawHandle};
        use windows_sys::Win32::{
            Foundation::{GENERIC_READ, GENERIC_WRITE},
            Security::SECURITY_ATTRIBUTES,
            Storage::FileSystem::{
                FileDispositionInfo, SetFileInformationByHandle, CREATE_NEW, DELETE,
                FILE_DISPOSITION_INFO, FILE_FLAG_WRITE_THROUGH,
            },
        };
        if name == temp {
            return snapshot_io("duplicate snapshot name", Err(invalid()));
        }
        self.verify_current("verify previous", name, previous)?;
        let user = User::current()?;
        let security = explicit_file_security(&user)?;
        let sa = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: security.0,
            bInheritHandle: 0,
        };
        let src = wide(self.path_for(temp)?.as_os_str())?;
        self.path_for(name)?;
        let dir_handle = self._dirs.last().ok_or_else(invalid)?.0;
        let parent = snapshot_io(
            "normalize pinned directory",
            normalized_handle_path(dir_handle),
        )?;
        let target = wide(OsStr::new(name))?;
        let absolute_target = wide(parent.join(name).as_os_str())?;
        let raw = unsafe {
            CreateFileW(
                src.as_ptr(),
                GENERIC_READ | GENERIC_WRITE | READ_CONTROL | DELETE,
                0,
                &sa,
                CREATE_NEW,
                FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_WRITE_THROUGH,
                0,
            )
        };
        if raw == INVALID_HANDLE_VALUE {
            return snapshot_io(
                "create exclusive temporary",
                Err(io::Error::last_os_error()),
            );
        }
        let h = Handle(raw);
        snapshot_io("temporary attributes", info(h.0, false))?;
        snapshot_io("temporary ACL", owner_only(h.0, &user, false))?;
        let id = snapshot_io("temporary identity", entry_identity(h.0))?;
        let mut file = h.into_file();
        let mut published = false;
        let result = (|| {
            snapshot_io("write temporary", file.write_all(bytes))?;
            snapshot_io("flush temporary", file.sync_all())?;
            let handle = file.as_raw_handle() as HANDLE;
            snapshot_io(
                "verify temporary name",
                verify_handle_name(handle, &parent, temp),
            )?;
            snapshot_retry("atomic rename", previous.is_some(), || {
                self.verify_current("verify before rename", name, previous)?;
                // Keep the operation tied to the same open directory and
                // same open file. A simple basename avoids DOS aliases and
                // Win32 path reinterpretation in the rename buffer.
                match rename_on_handle(handle, dir_handle, &target, previous.is_some()) {
                    Ok(()) => Ok(()),
                    Err(e) if e.raw_os_error() == Some(87) => {
                        // Some Win32 implementations reject the documented
                        // RootDirectory form. Only use the verified canonical
                        // absolute name if the source is still unchanged, and
                        // the exact previous identity is still present.
                        snapshot_io(
                            "verify fallback source",
                            verify_handle_name(handle, &parent, temp),
                        )?;
                        self.verify_current("verify fallback previous", name, previous)?;
                        eprintln!(
                            "TERN-SNAPSHOT: relative rename unsupported; canonical path fallback"
                        );
                        rename_on_handle(handle, 0, &absolute_target, previous.is_some())
                    }
                    Err(e) => Err(e),
                }
            })?;
            published = true;
            snapshot_io(
                "verify renamed handle",
                verify_handle_name(handle, &parent, name),
            )?;
            snapshot_io("flush published", file.sync_all())?;
            if snapshot_io(
                "published identity",
                entry_identity(file.as_raw_handle() as HANDLE),
            )? != id
            {
                return snapshot_io("changed published identity", Err(invalid()));
            }
            Ok(id)
        })();
        if result.is_err() && !published {
            // Delete only our still-open failed temporary object, never a name
            // that another process might have substituted.
            let disposition = FILE_DISPOSITION_INFO { DeleteFile: 1 };
            unsafe {
                SetFileInformationByHandle(
                    file.as_raw_handle() as HANDLE,
                    FileDispositionInfo,
                    (&disposition as *const FILE_DISPOSITION_INFO).cast(),
                    size_of::<FILE_DISPOSITION_INFO>() as u32,
                );
            }
        }
        // After a successful same-handle rename, close our exclusive file
        // handle and verify the published *name* still resolves to the same
        // full ID. Never rebase to a different identity after publication.
        if result.is_ok() {
            drop(file);
            if let Err(e) = self.verify_current("verify published name", name, Some(id)) {
                let target_exists = std::fs::symlink_metadata(self.path_for(name)?).is_ok();
                let temp_exists = std::fs::symlink_metadata(self.path_for(temp)?).is_ok();
                eprintln!(
                    "TERN-SNAPSHOT: after close target_visible={target_exists}, temp_visible={temp_exists}"
                );
                return Err(e);
            }
        }
        result
    }
}
