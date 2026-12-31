//! Explicit local managed-output lifecycle. Only indexed, unchanged artifacts
//! are removed. A private Linux directory + cooperative flock is not a sandbox
//! against another malicious process running as the same user.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::{
        fd::AsRawFd,
        unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    },
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const DIR: &str = ".tern-build";
const INDEX: &str = "index.json";
const INDEX_MAX: u64 = 65536;
const FILE_MAX: u64 = 64 * 1024 * 1024;
const MAX_ENTRIES: usize = 128;

fn denied() -> io::Error {
    io::Error::other(
        "managed output directory or index is unsafe, changed or incomplete; inspect it manually",
    )
}
fn uid() -> u32 {
    // SAFETY: no arguments or referenced memory.
    unsafe { libc::geteuid() }
}
fn stem_ok(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.as_bytes()[0].is_ascii_alphanumeric()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
fn output_mode(name: &str) -> Option<u32> {
    for profile in ["release", "debug", "size"] {
        if name
            .strip_suffix(&format!("-native-{profile}"))
            .is_some_and(stem_ok)
        {
            return Some(0o700);
        }
        if name
            .strip_suffix(&format!("-wasm-{profile}.wasm"))
            .is_some_and(stem_ok)
        {
            return Some(0o600);
        }
    }
    None
}
fn valid_dir(meta: &fs::Metadata) -> bool {
    meta.is_dir() && meta.uid() == uid() && meta.mode() & 0o7777 == 0o700
}
fn valid_file(meta: &fs::Metadata, mode: u32, cap: u64) -> bool {
    meta.is_file()
        && meta.uid() == uid()
        && meta.nlink() == 1
        && meta.mode() & 0o7777 == mode
        && meta.len() <= cap
}
fn same_file(a: &fs::Metadata, b: &fs::Metadata) -> bool {
    a.dev() == b.dev() && a.ino() == b.ino()
}
fn open_checked(path: &Path, mode: u32, cap: u64) -> io::Result<(File, fs::Metadata)> {
    let f = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    let m = f.metadata()?;
    if !valid_file(&m, mode, cap) {
        return Err(denied());
    }
    Ok((f, m))
}
fn read_checked(path: &Path, mode: u32, cap: u64) -> io::Result<Vec<u8>> {
    let (mut f, before) = open_checked(path, mode, cap)?;
    let mut bytes = Vec::new();
    (&mut f).take(cap + 1).read_to_end(&mut bytes)?;
    let after = f.metadata()?;
    if !valid_file(&after, mode, cap)
        || before.len() != bytes.len() as u64
        || after.len() != before.len()
        || before.mtime() != after.mtime()
        || before.mtime_nsec() != after.mtime_nsec()
        || before.ctime() != after.ctime()
        || before.ctime_nsec() != after.ctime_nsec()
    {
        return Err(denied());
    }
    Ok(bytes)
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    bytes: u64,
    mode: u32,
    sha256: String,
}
fn describe(bytes: &[u8], mode: u32) -> Entry {
    Entry {
        bytes: bytes.len() as u64,
        mode,
        sha256: format!("{:x}", Sha256::digest(bytes)),
    }
}
type Entries = BTreeMap<String, Entry>;
fn parse_index(bytes: &[u8]) -> io::Result<Entries> {
    let value = tern_json_core::strict_value(bytes).ok_or_else(denied)?;
    let obj = value
        .as_object()
        .filter(|m| m.len() == 2 && m.get("format") == Some(&json!(1)))
        .ok_or_else(denied)?;
    let arr = obj
        .get("entries")
        .and_then(Value::as_array)
        .filter(|a| a.len() <= MAX_ENTRIES)
        .ok_or_else(denied)?;
    let mut entries = Entries::new();
    for row in arr {
        let row = row
            .as_object()
            .filter(|m| m.len() == 4)
            .ok_or_else(denied)?;
        let name = row.get("name").and_then(Value::as_str).ok_or_else(denied)?;
        let mode = output_mode(name).ok_or_else(denied)?;
        if row.get("mode").and_then(Value::as_u64) != Some(mode as u64) {
            return Err(denied());
        }
        let bytes = row
            .get("bytes")
            .and_then(Value::as_u64)
            .filter(|n| *n > 0 && *n <= FILE_MAX)
            .ok_or_else(denied)?;
        let sha256 = row
            .get("sha256")
            .and_then(Value::as_str)
            .filter(|s| {
                s.len() == 64
                    && s.bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            })
            .ok_or_else(denied)?
            .to_owned();
        if entries
            .insert(
                name.to_owned(),
                Entry {
                    bytes,
                    mode,
                    sha256,
                },
            )
            .is_some()
        {
            return Err(denied());
        }
    }
    Ok(entries)
}
fn index_bytes(entries: &Entries) -> Vec<u8> {
    let rows = entries
        .iter()
        .map(|(name, e)| json!({"name":name,"bytes":e.bytes,"mode":e.mode,"sha256":e.sha256}))
        .collect::<Vec<_>>();
    let mut b =
        serde_json::to_vec(&json!({"format":1,"entries":rows})).expect("index serialization");
    b.push(b'\n');
    b
}
fn new_file(path: &Path, bytes: &[u8], mode: u32) -> io::Result<()> {
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(path)?;
    // Set exact permissions through the open file, independent of umask.
    f.set_permissions(fs::Permissions::from_mode(mode))?;
    f.write_all(bytes)?;
    f.sync_all()
}
struct Managed {
    dir: File,
    path: PathBuf,
    anchored: PathBuf,
    bytes: Vec<u8>,
    entries: Entries,
}
impl Managed {
    fn open(root: &Path, create: bool) -> io::Result<Option<Self>> {
        let path = root.join(DIR);
        let mut created = false;
        match fs::symlink_metadata(&path) {
            Ok(m) if valid_dir(&m) => {}
            Ok(_) => return Err(denied()),
            Err(e) if e.kind() == io::ErrorKind::NotFound && !create => return Ok(None),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                fs::DirBuilder::new().mode(0o700).create(&path)?;
                created = true;
            }
            Err(e) => return Err(e),
        }
        let dir = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&path)?;
        if !valid_dir(&dir.metadata()?) {
            return Err(denied());
        }
        // SAFETY: valid open directory fd; lock held until File is dropped.
        if unsafe { libc::flock(dir.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            return Err(io::Error::other("managed directory is busy"));
        }
        let anchored = PathBuf::from(format!("/proc/self/fd/{}", dir.as_raw_fd()));
        if !same_file(&dir.metadata()?, &fs::symlink_metadata(&path)?) {
            return Err(denied());
        }
        if created {
            if fs::read_dir(&anchored)?.next().is_some() {
                return Err(denied());
            }
            new_file(&anchored.join(INDEX), &index_bytes(&Entries::new()), 0o600)?;
            dir.sync_all()?;
        }
        let bytes = read_checked(&anchored.join(INDEX), 0o600, INDEX_MAX)?;
        let entries = parse_index(&bytes)?;
        let m = Self {
            dir,
            path,
            anchored,
            bytes,
            entries,
        };
        m.validate()?;
        Ok(Some(m))
    }
    fn verify_entry(&self, name: &str, e: &Entry) -> io::Result<()> {
        let bytes = read_checked(&self.anchored.join(name), e.mode, FILE_MAX)?;
        if describe(&bytes, e.mode) != *e {
            return Err(denied());
        }
        Ok(())
    }
    fn verify_index(&self) -> io::Result<()> {
        if !same_file(&self.dir.metadata()?, &fs::symlink_metadata(&self.path)?)
            || !valid_dir(&self.dir.metadata()?)
            || read_checked(&self.anchored.join(INDEX), 0o600, INDEX_MAX)? != self.bytes
        {
            return Err(denied());
        }
        Ok(())
    }
    fn validate(&self) -> io::Result<()> {
        self.verify_index()?;
        let mut expected = self.entries.keys().cloned().collect::<BTreeSet<_>>();
        expected.insert(INDEX.to_owned());
        for item in fs::read_dir(&self.anchored)? {
            let name = item?.file_name().into_string().map_err(|_| denied())?;
            if !expected.remove(&name) {
                return Err(denied());
            }
        }
        if !expected.is_empty() {
            return Err(denied());
        }
        for (name, e) in &self.entries {
            self.verify_entry(name, e)?;
        }
        Ok(())
    }
    fn stage(&self, bytes: &[u8], mode: u32) -> io::Result<PathBuf> {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let p = self
            .anchored
            .join(format!(".stage-{}-{stamp}", std::process::id()));
        new_file(&p, bytes, mode)?;
        Ok(p)
    }
}

pub fn publish(
    root: &Path,
    entry: &Path,
    bin: &Path,
    wasm: bool,
    profile: &str,
) -> io::Result<PathBuf> {
    let stem = entry
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| stem_ok(s))
        .ok_or_else(|| {
            io::Error::other("managed build requires ASCII source stem (1..64, alnum/_/-)")
        })?;
    let name = format!(
        "{stem}-{}-{profile}{}",
        if wasm { "wasm" } else { "native" },
        if wasm { ".wasm" } else { "" }
    );
    let mode = output_mode(&name).ok_or_else(denied)?;
    // Linker outputs are in our private temporary directory, never input paths.
    let mut bytes = Vec::new();
    File::open(bin)?
        .take(FILE_MAX + 1)
        .read_to_end(&mut bytes)?;
    if bytes.is_empty() || bytes.len() as u64 > FILE_MAX {
        return Err(denied());
    }
    let m = Managed::open(root, true)?.ok_or_else(denied)?;
    let mut next = m.entries.clone();
    next.insert(name.clone(), describe(&bytes, mode));
    if next.len() > MAX_ENTRIES {
        return Err(denied());
    }
    let next_bytes = index_bytes(&next);
    if next_bytes.len() as u64 > INDEX_MAX {
        return Err(denied());
    }
    let output = m.anchored.join(&name);
    m.validate()?;
    let staged = m.stage(&bytes, mode)?;
    m.verify_index()?;
    if let Some(old) = m.entries.get(&name) {
        m.verify_entry(&name, old)?;
        fs::rename(&staged, &output)?;
    } else {
        // Hard-link creation is no-clobber. Remove our staging name only.
        fs::hard_link(&staged, &output)?;
        fs::remove_file(&staged)?;
    }
    let staged_index = m.stage(&next_bytes, 0o600)?;
    m.verify_index()?;
    fs::rename(staged_index, m.anchored.join(INDEX))?;
    m.dir.sync_all()?;
    // Validate committed outputs without reopening/locking a second time.
    let result = Managed {
        bytes: next_bytes,
        entries: next,
        ..m
    };
    result.validate()?;
    Ok(result.path.join(name))
}
pub fn clean(args: impl Iterator<Item = String>) -> io::Result<()> {
    let mut root = None;
    let mut dry = false;
    for arg in args {
        if arg == "--dry-run" && !dry {
            dry = true;
        } else if arg.starts_with('-') || root.replace(PathBuf::from(arg)).is_some() {
            return Err(io::Error::other("usage: clean [PROJECT] [--dry-run]"));
        }
    }
    let requested = root.unwrap_or_else(|| PathBuf::from("."));
    let meta = fs::symlink_metadata(&requested)?;
    if !meta.is_dir() || meta.file_type().is_symlink() {
        return Err(denied());
    }
    let root = fs::canonicalize(requested)?;
    let Some(m) = Managed::open(&root, false)? else {
        println!("0 managed artifacts");
        return Ok(());
    };
    m.validate()?;
    for (name, e) in &m.entries {
        if !dry {
            m.verify_index()?;
            m.verify_entry(name, e)?;
            fs::remove_file(m.anchored.join(name))?;
        }
        println!("{} {name}", if dry { "Would remove" } else { "Removed" });
    }
    if !dry {
        m.verify_index()?;
        if fs::read_dir(&m.anchored)?.count() != 1 {
            return Err(denied());
        }
        fs::remove_file(m.anchored.join(INDEX))?;
        m.dir.sync_all()?;
        if !same_file(&m.dir.metadata()?, &fs::symlink_metadata(&m.path)?) {
            return Err(denied());
        }
        fs::remove_dir(&m.path)?;
    }
    println!(
        "{} managed artifacts{}",
        m.entries.len(),
        if dry { " (dry-run)" } else { "" }
    );
    Ok(())
}
