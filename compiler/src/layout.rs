//! Bounded copyable aggregate layout validation. Values never contain heap owners,
//! loans or raw pointers except existing static String literals. Conservative
//! 8-byte words bound native and Wasm value sizes, independent of LLVM target.
use crate::{syntax::*, Error, Res};
use std::collections::{BTreeMap, BTreeSet};
const MAX_WORDS: usize = 8192;
const MAX_DEPTH: usize = 12;
const MAX_NODES: usize = 8192;
const MAX_RECORDS: usize = 1024;
#[derive(Debug, Clone, Copy)]
pub struct Layout {
    pub words: usize,
    pub depth: usize,
    pub nodes: usize,
}
pub struct Layouts<'a> {
    defs: BTreeMap<usize, &'a RecordDef>,
    memo: BTreeMap<usize, Layout>,
    visiting: BTreeSet<usize>,
    order: Vec<&'a RecordDef>,
}
fn err(s: Span, message: &str) -> Error {
    Error::at("TERN-E0260", s, message)
}
fn bounded(l: Layout, s: Span) -> Res<Layout> {
    if l.words > MAX_WORDS {
        return Err(err(
            s,
            "aggregate exceeds conservative 64 KiB by-value layout limit",
        ));
    }
    if l.nodes > MAX_NODES {
        return Err(err(
            s,
            "aggregate expanded type/serialization node limit exceeded",
        ));
    }
    if l.depth > MAX_DEPTH {
        return Err(err(s, "aggregate nesting depth exceeds 12"));
    }
    Ok(l)
}
impl<'a> Layouts<'a> {
    pub fn new(records: &'a [RecordDef]) -> Res<Self> {
        if records.len() > MAX_RECORDS {
            return Err(err(Span::default(), "program exceeds 1024 nominal records"));
        }
        let mut defs = BTreeMap::new();
        for r in records {
            if defs.insert(r.id, r).is_some() {
                return Err(err(r.s, "duplicate record identity"));
            }
        }
        let mut l = Self {
            defs,
            memo: BTreeMap::new(),
            visiting: BTreeSet::new(),
            order: Vec::new(),
        };
        for r in records {
            l.record(r.id, r.s, 0)?;
        }
        Ok(l)
    }
    pub fn ordered(&self) -> &[&'a RecordDef] {
        &self.order
    }
    pub fn checked(&mut self, t: Ty, s: Span) -> Res<Layout> {
        self.value(t, s, 0)
    }
    fn record(&mut self, id: usize, s: Span, level: usize) -> Res<Layout> {
        if level > MAX_DEPTH {
            return Err(err(s, "aggregate nesting depth exceeds 12"));
        }
        if let Some(l) = self.memo.get(&id) {
            return Ok(*l);
        }
        let record = *self
            .defs
            .get(&id)
            .ok_or_else(|| err(s, "unknown record identity in layout"))?;
        if record.owning {
            let shape = crate::affine_record::Layout::checked(id, &record.fields)
                .map_err(|_| err(s, "invalid owning record layout"))?;
            let l = Layout {
                words: shape.stack_words() as usize,
                depth: 1,
                nodes: shape.fields().len() + 1,
            };
            self.memo.insert(id, l);
            self.order.push(record);
            return Ok(l);
        }
        if !self.visiting.insert(id) {
            return Err(err(s, "recursive by-value record layout is not allowed"));
        }
        let mut words = 0usize;
        let mut depth = 0usize;
        let mut nodes = 1usize;
        for (_, t) in &record.fields {
            let l = self.value(*t, record.s, level + 1)?;
            words = words
                .checked_add(l.words)
                .ok_or_else(|| err(s, "aggregate layout overflow"))?;
            depth = depth.max(l.depth);
            nodes = nodes
                .checked_add(l.nodes)
                .ok_or_else(|| err(record.s, "aggregate node overflow"))?;
            bounded(
                Layout {
                    words,
                    depth: depth + 1,
                    nodes,
                },
                record.s,
            )?;
        }
        let l = bounded(
            Layout {
                words,
                depth: depth + 1,
                nodes,
            },
            record.s,
        )?;
        self.visiting.remove(&id);
        self.memo.insert(id, l);
        self.order.push(record);
        Ok(l)
    }
    fn value(&mut self, t: Ty, s: Span, level: usize) -> Res<Layout> {
        if level > MAX_DEPTH {
            return Err(err(s, "aggregate nesting depth exceeds 12"));
        }
        let layout = match t {
            Ty::Int | Ty::Float | Ty::Bool | Ty::String => Layout {
                words: 1,
                depth: 0,
                nodes: 1,
            },
            Ty::Record(id) => {
                if self.defs.get(&id).is_some_and(|r| r.owning) {
                    return Err(err(s, "own struct is not a copyable aggregate"));
                }
                return self.record(id, s, level);
            }
            Ty::OwnerRecord(id) => {
                if !self.defs.get(&id).is_some_and(|r| r.owning) {
                    return Err(err(s, "Own requires owning struct"));
                }
                return self.record(id, s, level);
            }
            Ty::Array(t, n) => {
                if n > 1024 {
                    return Err(err(s, "array exceeds 1024 elements"));
                }
                let x = self.value(t.ty(), s, level + 1)?;
                Layout {
                    words: x
                        .words
                        .checked_mul(n)
                        .ok_or_else(|| err(s, "aggregate layout overflow"))?,
                    depth: x.depth + 1,
                    nodes: 1 + x
                        .nodes
                        .checked_mul(n.max(1))
                        .ok_or_else(|| err(s, "aggregate node overflow"))?,
                }
            }
            Ty::Option(t) => {
                let x = self.value(t.ty(), s, level + 1)?;
                Layout {
                    words: 1 + x.words,
                    depth: x.depth + 1,
                    nodes: 1 + x.nodes,
                }
            }
            Ty::Result(a, b) => {
                let x = self.value(a.ty(), s, level + 1)?;
                let y = self.value(b.ty(), s, level + 1)?;
                Layout {
                    words: 1 + x.words + y.words,
                    depth: 1 + x.depth.max(y.depth),
                    nodes: 1 + x.nodes + y.nodes,
                }
            }
            _ => {
                return Err(err(
                    s,
                    "aggregate contains a noncopyable or unsupported value",
                ))
            }
        };
        bounded(layout, s)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cyclic_and_oversized_layouts() {
        let p = parse("struct A { b:Option<B> }\nstruct B { a:Array<A,0> }").unwrap();
        assert!(Layouts::new(&p.records).is_err());
        let p =
            parse("struct Row { a:Array<Int,1024> }\nstruct Table { rows:Array<Row,9> }").unwrap();
        assert!(Layouts::new(&p.records).is_err());
    }
}
