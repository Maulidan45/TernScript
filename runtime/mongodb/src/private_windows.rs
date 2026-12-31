//! Windows private files, owner-only DACL and pinned local ancestors.
use super::{BAD, R};
pub(super) fn identifier(s: &str) -> bool {
    s.len() <= 63
        && s.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
pub(super) fn env(key: &str) -> R<String> {
    std::env::var(key).map_err(|_| BAD)
}
pub(super) fn private_file(key: &str, max: u64) -> R<tern_win_private::PinnedPrivate> {
    tern_win_private::private_file(std::path::Path::new(&env(key)?), max).map_err(|_| BAD)
}
