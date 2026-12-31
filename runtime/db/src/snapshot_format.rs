//! Shared private TernDB snapshot format for the runtime and offline backup CLI.
use sha2::{Digest, Sha256};
use std::io;
pub const MAX_DB: usize = 4096 * 1024;
pub const MAGIC: &[u8; 8] = b"TERNDB1\0";
pub const HEADER: usize = 40;
fn invalid() -> io::Error {
    io::Error::other("invalid or unsafe database store")
}
fn word(bytes: &[u8]) -> usize {
    bytes
        .iter()
        .fold(0usize, |value, &byte| (value << 8) | usize::from(byte))
}
// Validate the canonical serialized TernDB SQLite header and bounded page-one
// schema b-tree envelope before any snapshot file is published. Full SQLite
// integrity and reserved schema checks still run when the store is opened.
pub fn validate_sqlite(body: &[u8]) -> io::Result<()> {
    if !(4096..=MAX_DB).contains(&body.len())
        || body.len() % 4096 != 0
        || !body.starts_with(b"SQLite format 3\0")
        || &body[16..18] != 4096u16.to_be_bytes().as_slice()
        || body[18] != 1
        || body[19] != 1
    {
        return Err(invalid());
    }
    let pages = body.len() / 4096;
    if word(&body[28..32]) != pages
        || body[20..24] != [0, 64, 32, 32]
        || word(&body[44..48]) != 4
        || word(&body[56..60]) != 1
        || body[72..92].iter().any(|&byte| byte != 0)
    {
        return Err(invalid());
    }
    let page = &body[..4096];
    let header_end = match page[100] {
        0x0d => 108, // leaf table page; sqlite_schema root
        0x05 if (2..=pages).contains(&word(&page[108..112])) => 112, // interior table page
        _ => return Err(invalid()),
    };
    let count = word(&page[103..105]);
    let content = word(&page[105..107]);
    let free = word(&page[101..103]);
    if count > (4096 - header_end) / 2
        || content < header_end + 2 * count
        || content > 4096
        || page[107] > 60
        || (free != 0 && !(content..=4092).contains(&free))
    {
        return Err(invalid());
    }
    let mut seen = [false; 4096];
    for i in 0..count {
        let offset = header_end + 2 * i;
        let cell = word(&page[offset..offset + 2]);
        if !(content..4096).contains(&cell) || seen[cell] {
            return Err(invalid());
        }
        seen[cell] = true;
    }
    Ok(())
}
pub fn decode(bytes: &[u8]) -> io::Result<&[u8]> {
    if bytes.len() < HEADER || &bytes[..8] != MAGIC {
        return Err(invalid());
    }
    let body = &bytes[HEADER..];
    validate_sqlite(body)?;
    if Sha256::digest(body)[..] != bytes[8..HEADER] {
        return Err(invalid());
    }
    Ok(body)
}
