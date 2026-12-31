//! Same owner-only bounded and pinned credential policy as native HTTP/Redis.
use super::{BAD, R};
pub(super) fn private_file(name: &str, max: u64) -> R<tern_win_private::PinnedPrivate> {
    tern_win_private::private_file(std::path::Path::new(name), max).map_err(|_| BAD)
}
