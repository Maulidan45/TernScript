//! Windows NTFS private-directory snapshots. SQLite continues to touch memory
//! only; snapshot publication uses a pinned directory, exclusive lock and
//! same-open-file atomic rename. Full power-loss qualification is separate.
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{self, Read},
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};
use tern_win_private::{EntryIdentity, SnapshotDirectory};
#[path = "snapshot_format.rs"]
mod snapshot_format;
pub use snapshot_format::MAX_DB;
use snapshot_format::{decode, validate_sqlite, HEADER, MAGIC};
static COUNTER: AtomicU64 = AtomicU64::new(0);
fn invalid() -> io::Error {
    io::Error::other("invalid or unsafe database store")
}
fn valid_name(n: &str) -> bool {
    !n.is_empty()
        && n.len() <= 64
        && n.as_bytes()[0].is_ascii_alphabetic()
        && n.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}
pub struct Store {
    pub name: String,
    dir: SnapshotDirectory,
    _lock: File,
    file: String,
    identity: Option<EntryIdentity>,
}
impl Store {
    pub fn open(name: &str) -> io::Result<(Self, Option<Vec<u8>>)> {
        if !valid_name(name) || std::env::var("TERN_ALLOW_DB_STORE").as_deref() != Ok(name) {
            return Err(invalid());
        }
        let path = std::env::var_os("TERN_DB_STORE_DIR").ok_or_else(invalid)?;
        let dir = SnapshotDirectory::open(Path::new(&path))?;
        let lock = dir.lock(&format!("{name}.lock"))?;
        let file = format!("{name}.terndb");
        let (identity, body) = match dir.read(&file)? {
            Some((f, id)) => {
                let size = f.metadata()?.len();
                if size > (MAX_DB + HEADER) as u64 || size < (HEADER + 4096) as u64 {
                    return Err(invalid());
                }
                let mut bytes = Vec::new();
                f.take((MAX_DB + HEADER + 1) as u64)
                    .read_to_end(&mut bytes)?;
                if bytes.len() as u64 != size {
                    return Err(invalid());
                }
                (Some(id), Some(decode(&bytes)?.to_vec()))
            }
            None => (None, None),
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
    pub fn save(&mut self, body: &[u8]) -> io::Result<()> {
        validate_sqlite(body).inspect_err(|_| {
            eprintln!("TERN-SNAPSHOT: SQLite snapshot format validation failed");
        })?;
        let temp = format!(
            ".{}.tmp.{}.{}",
            self.name,
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        );
        let mut bytes = Vec::with_capacity(HEADER + body.len());
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&Sha256::digest(body));
        bytes.extend_from_slice(body);
        let id = self.dir.publish(&self.file, &temp, self.identity, &bytes)?;
        self.identity = Some(id);
        Ok(())
    }
}
