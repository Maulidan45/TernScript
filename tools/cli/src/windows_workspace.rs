//! Windows-only private build workspace. No recursive cleanup of unknown paths.
use std::{
    ffi::{c_void, OsStr},
    fs, io,
    mem::{size_of, zeroed},
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::AsRawHandle},
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    time::{SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::{
    Foundation::{
        CloseHandle, LocalFree, ERROR_ALREADY_EXISTS, ERROR_INSUFFICIENT_BUFFER, GENERIC_WRITE,
        HANDLE, INVALID_HANDLE_VALUE, PSID,
    },
    Security::{
        Authorization::{
            ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
            GetSecurityInfo, SE_FILE_OBJECT,
        },
        EqualSid, GetAce, GetSecurityDescriptorControl, GetTokenInformation, IsValidSid, TokenUser,
        ACCESS_ALLOWED_ACE, ACE_HEADER, ACL, CONTAINER_INHERIT_ACE, DACL_SECURITY_INFORMATION,
        OBJECT_INHERIT_ACE, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES,
        SE_DACL_PROTECTED, TOKEN_QUERY, TOKEN_USER,
    },
    Storage::FileSystem::{
        CreateDirectoryW, CreateFileW, FileDispositionInfo, GetFileInformationByHandle,
        SetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, DELETE, FILE_ALL_ACCESS,
        FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT, FILE_DISPOSITION_INFO,
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_LIST_DIRECTORY,
        FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, READ_CONTROL,
    },
    System::Threading::{GetCurrentProcess, OpenProcessToken},
};
fn wide(s: &OsStr) -> io::Result<Vec<u16>> {
    let mut result: Vec<u16> = s.encode_wide().collect();
    if result.contains(&0) {
        return Err(io::Error::other("NUL in path"));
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
struct UserSid {
    _buffer: Vec<usize>,
    sid: PSID,
    text: String,
}
impl UserSid {
    fn current() -> io::Result<Self> {
        unsafe {
            let mut token = 0;
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                return Err(io::Error::last_os_error());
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
                return Err(io::Error::other("cannot size user SID"));
            }
            let mut buffer = vec![0usize; (bytes as usize).div_ceil(size_of::<usize>())];
            if GetTokenInformation(
                token.0,
                TokenUser,
                buffer.as_mut_ptr().cast(),
                bytes,
                &mut bytes,
            ) == 0
            {
                return Err(io::Error::last_os_error());
            }
            let sid = (*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid;
            if sid.is_null() || IsValidSid(sid) == 0 {
                return Err(io::Error::other("invalid user SID"));
            }
            let mut raw = null_mut();
            if ConvertSidToStringSidW(sid, &mut raw) == 0 {
                return Err(io::Error::last_os_error());
            }
            let _guard = Local(raw.cast());
            let mut length = 0;
            while length < 256 && *raw.add(length) != 0 {
                length += 1;
            }
            if length == 0 || length == 256 {
                return Err(io::Error::other("invalid SID string"));
            }
            let text = String::from_utf16(std::slice::from_raw_parts(raw, length))
                .map_err(io::Error::other)?;
            if !text.starts_with("S-1-")
                || !text
                    .bytes()
                    .all(|b| b.is_ascii_digit() || b == b'-' || b == b'S')
            {
                return Err(io::Error::other("invalid SID representation"));
            }
            Ok(Self {
                _buffer: buffer,
                sid,
                text,
            })
        }
    }
}
fn verify(handle: HANDLE, user: &UserSid) -> io::Result<()> {
    unsafe {
        let mut info: BY_HANDLE_FILE_INFORMATION = zeroed();
        if GetFileInformationByHandle(handle, &mut info) == 0 {
            return Err(io::Error::last_os_error());
        }
        if info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY == 0
            || info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
        {
            return Err(io::Error::other(
                "private directory replaced or reparse point",
            ));
        }
        let mut owner = null_mut();
        let mut dacl: *mut ACL = null_mut();
        let mut descriptor: PSECURITY_DESCRIPTOR = null_mut();
        let err = GetSecurityInfo(
            handle,
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            &mut dacl,
            null_mut(),
            &mut descriptor,
        );
        let _guard = Local(descriptor);
        if err != 0 {
            return Err(io::Error::from_raw_os_error(err as i32));
        }
        let mut control = 0;
        let mut revision = 0;
        if descriptor.is_null()
            || owner.is_null()
            || dacl.is_null()
            || EqualSid(owner, user.sid) == 0
            || GetSecurityDescriptorControl(descriptor, &mut control, &mut revision) == 0
            || control & SE_DACL_PROTECTED == 0
            || (*dacl).AceCount != 1
        {
            return Err(io::Error::other("private directory owner/DACL mismatch"));
        }
        let mut ace = null_mut();
        if GetAce(dacl, 0, &mut ace) == 0 || ace.is_null() {
            return Err(io::Error::other("invalid private ACL"));
        }
        let header = &*ace.cast::<ACE_HEADER>();
        if header.AceType != 0 || (header.AceSize as usize) < size_of::<ACCESS_ALLOWED_ACE>() {
            return Err(io::Error::other("invalid private access ACE"));
        }
        let ace = &*ace.cast::<ACCESS_ALLOWED_ACE>();
        if ace.Header.AceType != 0
            || ace.Header.AceFlags != (OBJECT_INHERIT_ACE | CONTAINER_INHERIT_ACE) as u8
            || ace.Mask != FILE_ALL_ACCESS
            || EqualSid((&ace.SidStart as *const u32).cast_mut().cast(), user.sid) == 0
        {
            return Err(io::Error::other(
                "private directory has unexpected access grants",
            ));
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DirectoryIdentity {
    serial: u32,
    high: u32,
    low: u32,
    created_high: u32,
    created_low: u32,
}
fn identity(handle: HANDLE) -> io::Result<DirectoryIdentity> {
    unsafe {
        let mut info: BY_HANDLE_FILE_INFORMATION = zeroed();
        if GetFileInformationByHandle(handle, &mut info) == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(DirectoryIdentity {
            serial: info.dwVolumeSerialNumber,
            high: info.nFileIndexHigh,
            low: info.nFileIndexLow,
            created_high: info.ftCreationTime.dwHighDateTime,
            created_low: info.ftCreationTime.dwLowDateTime,
        })
    }
}
pub struct Temp {
    pub path: PathBuf,
    handle: Option<Handle>,
    identity: DirectoryIdentity,
}
impl Temp {
    pub fn create() -> io::Result<Self> {
        let user = UserSid::current()?;
        let sddl = wide(OsStr::new(&format!(
            "O:{}D:P(A;OICI;FA;;;{})",
            user.text, user.text
        )))?;
        let mut descriptor = null_mut();
        unsafe {
            if ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                1,
                &mut descriptor,
                null_mut(),
            ) == 0
            {
                return Err(io::Error::last_os_error());
            }
        }
        let _descriptor = Local(descriptor);
        let sa = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor,
            bInheritHandle: 0,
        };
        let parent = fs::canonicalize(std::env::temp_dir())?;
        for attempt in 0..64 {
            let path = parent.join(format!(
                "tern-win-{}-{}-{attempt}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos()
            ));
            let wp = wide(path.as_os_str())?;
            unsafe {
                if CreateDirectoryW(wp.as_ptr(), &sa) == 0 {
                    let e = io::Error::last_os_error();
                    if e.raw_os_error() == Some(ERROR_ALREADY_EXISTS as i32) {
                        continue;
                    }
                    return Err(e);
                }
                // No FILE_SHARE_DELETE: pin the directory while external tools
                // access its children. Do not request DELETE on this handle:
                // LLVM/Lld must be able to open the directory without granting
                // delete sharing. The owner-only protected DACL is unchanged.
                let raw = CreateFileW(
                    wp.as_ptr(),
                    FILE_LIST_DIRECTORY | FILE_READ_ATTRIBUTES | READ_CONTROL,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    null(),
                    OPEN_EXISTING,
                    FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
                    0,
                );
                if raw == INVALID_HANDLE_VALUE {
                    return Err(io::Error::last_os_error());
                }
                let handle = Handle(raw);
                verify(handle.0, &user)?;
                let identity = identity(handle.0)?;
                return Ok(Self {
                    path,
                    handle: Some(handle),
                    identity,
                });
            }
        }
        Err(io::Error::other("cannot create private Windows workspace"))
    }
    pub fn file(&self, name: &'static str) -> PathBuf {
        self.path.join(name)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        // Fixed names only; no traversal or adoption of a substituted folder.
        for name in [
            "program.ll",
            "program.obj",
            "console.c",
            "program.exe",
            "program.wasm",
            "imports.txt",
        ] {
            let _ = fs::remove_file(self.path.join(name));
        }
        // Child cleanup finished while pinned. Reopen only for deletion;
        // the pin deliberately denies delete sharing so it must close first.
        // If the path was replaced, or owner/DACL or identity changed, keep it.
        drop(self.handle.take());
        let Ok(wp) = wide(self.path.as_os_str()) else {
            return;
        };
        let Ok(user) = UserSid::current() else { return };
        unsafe {
            let raw = CreateFileW(
                wp.as_ptr(),
                FILE_READ_ATTRIBUTES | READ_CONTROL | DELETE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
                0,
            );
            if raw == INVALID_HANDLE_VALUE {
                return;
            }
            let handle = Handle(raw);
            if verify(handle.0, &user).is_err() || identity(handle.0).ok() != Some(self.identity) {
                return;
            }
            let info = FILE_DISPOSITION_INFO { DeleteFile: 1 };
            // Exact, reverified empty directory only. Unexpected files are kept.
            SetFileInformationByHandle(
                handle.0,
                FileDispositionInfo,
                (&info as *const FILE_DISPOSITION_INFO).cast(),
                size_of::<FILE_DISPOSITION_INFO>() as u32,
            );
        }
    }
}
pub fn publish_new(src: &Path, dest: &Path) -> io::Result<()> {
    // Only normal local output paths; no NT device names or alternate streams.
    use std::path::{Component, Prefix};
    let name = dest
        .file_name()
        .and_then(OsStr::to_str)
        .ok_or_else(|| io::Error::other("invalid output file name"))?;
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end_matches(' ')
        .to_ascii_uppercase();
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ((stem.starts_with("COM") || stem.starts_with("LPT"))
        && stem.chars().count() == 4
        && stem
            .chars()
            .last()
            .is_some_and(|c| c.is_ascii_digit() || matches!(c, '¹' | '²' | '³')))
        || dest.components().any(|c| match c {
            Component::Prefix(p) => {
                !dest.is_absolute()
                    || !matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
            }
            Component::Normal(part) => part.to_str().is_none_or(|part| {
                part.contains(':') || part.ends_with('.') || part.ends_with(' ')
            }),
            _ => false,
        })
    {
        return Err(io::Error::other(
            "device, network, stream, or ambiguous output path denied",
        ));
    }
    // CREATE_NEW plus exclusive sharing prevents replacement or reading a
    // partial output. On write failure, delete by the still-open exact handle.
    let mut input = fs::File::open(src)?;
    let mut output = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .access_mode(GENERIC_WRITE | DELETE)
        .share_mode(0)
        .open(dest)?;
    let result = io::copy(&mut input, &mut output).and_then(|_| output.sync_all());
    if result.is_err() {
        let disposition = FILE_DISPOSITION_INFO { DeleteFile: 1 };
        unsafe {
            SetFileInformationByHandle(
                output.as_raw_handle() as HANDLE,
                FileDispositionInfo,
                (&disposition as *const FILE_DISPOSITION_INFO).cast(),
                size_of::<FILE_DISPOSITION_INFO>() as u32,
            );
        }
    }
    result.map(|_| ())
}

/// Local developer project directory held open without FILE_SHARE_DELETE.
/// The invoking developer must control/trust cwd and its parents; this is not
/// an arbitrary same-account filesystem sandbox. Reject every encountered
/// reparse point and ambiguous/local-device path before writing new files.
struct ProjectPin {
    path: PathBuf,
    _pins: Vec<Handle>,
}
impl ProjectPin {
    fn pin(path: PathBuf) -> io::Result<Self> {
        use std::path::{Component, Prefix};
        if !path.is_absolute()
            || !matches!(path.components().next(),Some(Component::Prefix(p)) if matches!(p.kind(),Prefix::Disk(_)|Prefix::VerbatimDisk(_)))
            || path.components().any(|component| match component {
                Component::Normal(part) => part
                    .to_str()
                    .is_none_or(|s| s.contains(':') || s.ends_with('.') || s.ends_with(' ')),
                Component::CurDir | Component::ParentDir => true,
                _ => false,
            })
        {
            return Err(io::Error::other(
                "project must use a normal local disk path",
            ));
        }
        let mut ancestors = path
            .ancestors()
            .filter(|a| a.is_absolute())
            .collect::<Vec<_>>();
        ancestors.reverse();
        let mut pins = Vec::with_capacity(ancestors.len());
        for dir in ancestors {
            let w = wide(dir.as_os_str())?;
            unsafe {
                let raw = CreateFileW(
                    w.as_ptr(),
                    FILE_READ_ATTRIBUTES,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    null(),
                    OPEN_EXISTING,
                    FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
                    0,
                );
                if raw == INVALID_HANDLE_VALUE {
                    return Err(io::Error::last_os_error());
                }
                let handle = Handle(raw);
                let mut info: BY_HANDLE_FILE_INFORMATION = zeroed();
                if GetFileInformationByHandle(handle.0, &mut info) == 0 {
                    return Err(io::Error::last_os_error());
                }
                if info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY == 0
                    || info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
                {
                    return Err(io::Error::other(
                        "project directory is not regular or is a reparse point",
                    ));
                }
                pins.push(handle);
            }
        }
        if pins.is_empty() {
            return Err(io::Error::other("project directory not pinned"));
        }
        Ok(Self { path, _pins: pins })
    }
    fn write_basic(&self) -> io::Result<()> {
        use std::io::Write;
        let source = self.path.join("main.tern");
        let manifest = self.path.join("ternscript.toml");
        for path in [&source, &manifest] {
            match fs::symlink_metadata(path) {
                Ok(_) => {
                    return Err(io::Error::new(
                        io::ErrorKind::AlreadyExists,
                        "init refuses to replace main.tern or ternscript.toml",
                    ))
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        let name = self
            .path
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or("app");
        let text = crate::scaffold_core::basic_manifest(name);
        // CREATE_NEW is authoritative; no existing path or file is truncated.
        // A partial scaffold on write failure is retained for inspection.
        for (path, data) in [
            (source, crate::scaffold_core::BASIC_SOURCE.as_bytes()),
            (manifest, text.as_bytes()),
        ] {
            let mut f = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .share_mode(0)
                .open(path)?;
            f.write_all(data)?;
            f.sync_all()?;
        }
        Ok(())
    }
}
// The local generated project store is a named, owner-only directory. Never
// adopt an insecure existing directory, repair ACLs, or follow a reparse point.
pub(crate) fn normal_local_disk_path(path: &Path) -> io::Result<PathBuf> {
    use std::path::{Component, Prefix};
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return Err(io::Error::other("expected local disk path"));
    };
    let letter = match prefix.kind() {
        Prefix::Disk(n) | Prefix::VerbatimDisk(n) => n,
        _ => return Err(io::Error::other("expected local disk path")),
    };
    if parts.next() != Some(Component::RootDir) {
        return Err(io::Error::other("expected absolute path"));
    }
    let mut normal = PathBuf::from(format!("{}:\\", char::from(letter)));
    for part in parts {
        let Component::Normal(name) = part else {
            return Err(io::Error::other("invalid local path component"));
        };
        let text = name
            .to_str()
            .ok_or_else(|| io::Error::other("invalid local path encoding"))?;
        if text.contains(':') || text.ends_with('.') || text.ends_with(' ') {
            return Err(io::Error::other("ambiguous local path"));
        }
        normal.push(name);
    }
    if fs::canonicalize(&normal)? != fs::canonicalize(path)? {
        return Err(io::Error::other("local path alias mismatch"));
    }
    Ok(normal)
}
pub(crate) struct DevStore {
    pub path: PathBuf,
    _pin: ProjectPin,
    _owner: Handle,
}
impl DevStore {
    pub fn open(path: PathBuf) -> io::Result<Self> {
        let user = UserSid::current()?;
        let sddl = wide(OsStr::new(&format!(
            "O:{}D:P(A;OICI;FA;;;{})",
            user.text, user.text
        )))?;
        let mut descriptor = null_mut();
        unsafe {
            if ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                1,
                &mut descriptor,
                null_mut(),
            ) == 0
            {
                return Err(io::Error::last_os_error());
            }
        }
        let _descriptor = Local(descriptor.cast());
        let sa = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor,
            bInheritHandle: 0,
        };
        let wp = wide(path.as_os_str())?;
        unsafe {
            if CreateDirectoryW(wp.as_ptr(), &sa) == 0 {
                let e = io::Error::last_os_error();
                if e.raw_os_error() != Some(ERROR_ALREADY_EXISTS as i32) {
                    return Err(e);
                }
            }
            let pin = ProjectPin::pin(path.clone())?;
            let raw = CreateFileW(
                wp.as_ptr(),
                FILE_READ_ATTRIBUTES | READ_CONTROL,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
                0,
            );
            if raw == INVALID_HANDLE_VALUE {
                return Err(io::Error::last_os_error());
            }
            let owner = Handle(raw);
            verify(owner.0, &user)?;
            // Native NTFS SQLite only accepts ordinary local drive paths.
            // Convert the already-pinned canonical verbatim path and recheck
            // that the ordinary spelling resolves to the identical directory.
            let path = normal_local_disk_path(&path)?;
            Ok(Self {
                path,
                _pin: pin,
                _owner: owner,
            })
        }
    }
}
pub(crate) struct DevTemp {
    pub path: PathBuf,
    asset_pin: Option<ProjectPin>,
    _temp: Temp,
}
impl DevTemp {
    pub fn create() -> io::Result<Self> {
        let temp = Temp::create()?;
        let path = temp.path.clone();
        let asset = path.join("assets");
        fs::create_dir(&asset)?;
        let asset_pin = Some(ProjectPin::pin(asset)?);
        Ok(Self {
            path,
            asset_pin,
            _temp: temp,
        })
    }
}
impl Drop for DevTemp {
    fn drop(&mut self) {
        let assets = self.path.join("assets");
        // Only fixed files generated by dev, no recursive traversal, with
        // both private root and assets directory pinned against replacement.
        for n in [
            "index.html",
            "style.css",
            "app.mjs",
            "app.wasm",
            "tern-host.mjs",
            "contract-client.mjs",
            "contracts.json",
        ] {
            let _ = fs::remove_file(assets.join(n));
        }
        drop(self.asset_pin.take());
        let _ = fs::remove_dir(assets);
        for n in ["backend.exe", "dev.mjs", "dev_media.mjs", "dev.ready"] {
            let _ = fs::remove_file(self.path.join(n));
        }
    }
}
// A kill-on-close job owns Node and its native backend, including on a killed
// Windows CLI. The supervisor waits for a private one-use gate before spawning
// a backend, so job assignment failure cannot leave a listener behind.
pub(crate) fn run_dev_supervisor(
    mut command: std::process::Command,
    gate: &Path,
) -> io::Result<std::process::ExitStatus> {
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    unsafe {
        let raw = CreateJobObjectW(null(), null());
        if raw == 0 {
            return Err(io::Error::last_os_error());
        }
        let job = Handle(raw);
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(
            job.0,
            JobObjectExtendedLimitInformation,
            (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        let mut child = command.spawn()?;
        if AssignProcessToJobObject(job.0, child.as_raw_handle() as HANDLE) == 0 {
            let error = io::Error::last_os_error();
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }
        if let Err(e) = write_project_file(gate, b"ready\n") {
            let _ = child.kill();
            let _ = child.wait();
            return Err(e);
        }
        child.wait()
    }
}

fn write_project_file(path: &Path, data: &[u8]) -> io::Result<()> {
    use std::io::Write;
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .share_mode(0)
        .open(path)?;
    f.write_all(data)?;
    f.sync_all()
}

pub fn basic_project(command: &str, args: &[String]) -> Result<PathBuf, String> {
    use crate::scaffold_core::{windows_starter, WindowsStarter};
    let op = windows_starter(command, args)?;
    // Current working directory is an explicit operator context; canonicalize
    // this trusted path before pinning. Never canonicalize a child supplied by
    // the project name (which would adopt a junction or symlink target).
    let cwd = ProjectPin::pin(
        fs::canonicalize(std::env::current_dir().map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let result = match op {
        WindowsStarter::InitHere => {
            cwd.write_basic().map_err(|e| e.to_string())?;
            cwd.path.clone()
        }
        WindowsStarter::InitChild(name) => {
            let child = ProjectPin::pin(cwd.path.join(name)).map_err(|e| e.to_string())?;
            child.write_basic().map_err(|e| e.to_string())?;
            child.path.clone()
        }
        WindowsStarter::NewFullstack(name, port) => {
            let path = cwd.path.join(&name);
            fs::create_dir(&path).map_err(|e| e.to_string())?;
            let child = ProjectPin::pin(path).map_err(|e| e.to_string())?;
            let ui_path = child.path.join("ui");
            fs::create_dir(&ui_path).map_err(|e| e.to_string())?;
            let ui = ProjectPin::pin(ui_path).map_err(|e| e.to_string())?;
            for (filename, data) in crate::fullstack::files(&name, port) {
                let path = if let Some(n) = filename.strip_prefix("ui/") {
                    ui.path.join(n)
                } else {
                    child.path.join(filename)
                };
                write_project_file(&path, &data).map_err(|e| e.to_string())?;
            }
            let contract = crate::fullstack::contracts(&child.path.join("server.tern"), port)
                .map_err(|e| e.to_string())?;
            write_project_file(&ui.path.join("contracts.json"), &contract)
                .map_err(|e| e.to_string())?;
            child.path.clone()
        }
        WindowsStarter::New(name) => {
            let path = cwd.path.join(name);
            fs::create_dir(&path).map_err(|e| e.to_string())?;
            let child = ProjectPin::pin(path).map_err(|e| e.to_string())?;
            child.write_basic().map_err(|e| e.to_string())?;
            child.path.clone()
        }
    };
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_workspace_cleanup_and_existing_output_denial() {
        let t = Temp::create().expect("private Windows workspace");
        let root = t.path.clone();
        let a = t.file("program.ll");
        let b = t.file("program.obj");
        fs::write(&a, b"original").unwrap();
        fs::write(&b, b"existing").unwrap();
        assert!(publish_new(&a, &b).is_err());
        assert_eq!(fs::read(&b).unwrap(), b"existing");
        let c = t.file("program.exe");
        publish_new(&a, &c).unwrap();
        assert_eq!(fs::read(&c).unwrap(), b"original");
        assert!(publish_new(&a, &root.join("NUL.exe")).is_err());
        assert!(publish_new(&a, &root.join("program.exe:stream")).is_err());
        drop(t);
        assert!(!root.exists(), "verified directory should be removed");
    }
    #[test]
    fn pinned_directory_allows_child_rename_but_not_directory_swap() {
        let t = Temp::create().unwrap();
        let root = t.path.clone();
        let from = t.file("program.ll");
        let to = t.file("program.obj");
        fs::write(&from, b"child").unwrap();
        fs::rename(&from, &to).expect("renaming a child of pinned directory");
        assert_eq!(fs::read(&to).unwrap(), b"child");
        let moved = root.with_extension("moved");
        assert!(
            fs::rename(&root, &moved).is_err(),
            "directory pin must deny rename"
        );
        assert!(!moved.exists());
        drop(t);
        assert!(!root.exists());
    }
    #[test]
    fn unexpected_file_is_preserved() {
        let t = Temp::create().unwrap();
        let root = t.path.clone();
        let unrelated = root.join("keep.txt");
        fs::write(&unrelated, b"keep").unwrap();
        drop(t);
        assert_eq!(fs::read(&unrelated).unwrap(), b"keep");
        fs::remove_file(unrelated).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
