//! Windows persistent snapshots remain explicitly denied until their atomic
//! NTFS lock and publication semantics are verified. Windows SQLite memory
//! continues to use the same authorizer, prepared statements and resource caps.
use std::io;
pub const MAX_DB: usize = 4 * 1024 * 1024;
pub struct Store {
    pub name: String,
}
impl Store {
    pub fn open(_name: &str) -> io::Result<(Self, Option<Vec<u8>>)> {
        Err(io::Error::other(
            "Windows persistent database not yet supported",
        ))
    }
    pub fn save(&mut self, _body: &[u8]) -> io::Result<()> {
        Err(io::Error::other(
            "Windows persistent database not yet supported",
        ))
    }
}
