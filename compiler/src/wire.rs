//! Recursive copied numeric JSON wire values: i64 words, never language pointers.
//! Arrays/records flatten in declaration order; sums reserve tag and both payloads.
use crate::{syntax::*, Error, Res};
pub const MAX_WORDS: usize = 8192;
pub fn supported(t: Ty, records: &[RecordDef]) -> bool {
    fn walk(t: Ty, records: &[RecordDef], depth: usize) -> bool {
        if depth > 12 {
            return false;
        }
        match t {
            Ty::Int | Ty::Float | Ty::Bool => true,
            Ty::Record(id) => records
                .iter()
                .find(|r| r.id == id)
                .is_some_and(|r| r.fields.iter().all(|(_, t)| walk(*t, records, depth + 1))),
            Ty::Array(t, _) => walk(t.ty(), records, depth + 1),
            Ty::Option(t) => !matches!(t.ty(), Ty::Option(_)) && walk(t.ty(), records, depth + 1),
            Ty::Result(a, b) => {
                walk(a.ty(), records, depth + 1) && walk(b.ty(), records, depth + 1)
            }
            _ => false,
        }
    }
    walk(t, records, 0)
}
pub fn count(t: Ty, records: &[RecordDef], s: Span) -> Res<usize> {
    if !supported(t, records) {
        return Err(Error::at(
            "TERN-E0261",
            s,
            "wire value requires copyable Int, Float, Bool leaves; strings/owners are unsupported",
        ));
    }
    let n = crate::layout::Layouts::new(records)?.checked(t, s)?.words;
    if n > MAX_WORDS {
        return Err(Error::at("TERN-E0261", s, "wire word budget exceeded"));
    }
    Ok(n)
}

/// Untagged JSON Option uses null for None. Direct nesting would make
/// Some(None) indistinguishable from None; refuse such contract shapes
/// until a versioned tagged encoding exists. Static String output remains
/// supported by native HTTP, unlike incoming numeric wire values.
pub fn unambiguous(t: Ty, records: &[RecordDef]) -> bool {
    fn walk(t: Ty, records: &[RecordDef], depth: usize) -> bool {
        if depth > 12 {
            return false;
        }
        match t {
            Ty::Record(id) => records
                .iter()
                .find(|r| r.id == id)
                .is_some_and(|r| r.fields.iter().all(|(_, t)| walk(*t, records, depth + 1))),
            Ty::Array(t, _) => walk(t.ty(), records, depth + 1),
            Ty::Option(t) => !matches!(t.ty(), Ty::Option(_)) && walk(t.ty(), records, depth + 1),
            Ty::Result(a, b) => {
                walk(a.ty(), records, depth + 1) && walk(b.ty(), records, depth + 1)
            }
            _ => true,
        }
    }
    walk(t, records, 0)
}
