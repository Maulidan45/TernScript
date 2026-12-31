//! Canonical, bounded shapes for owning variant types.
//!
//! Prefix tags occupy four bits each, lowest nibble first. All tags are
//! nonzero; therefore the high end is canonical without an interner or
//! process-local IDs. The representation admits only scalar leaves,
//! Text/List owners and *owning* Option/Result nodes. It cannot encode
//! records, loans, copyable variants, references or user-controlled IDs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Shape(u128);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaf {
    Int,
    Float,
    Bool,
    String,
    Text,
    IntList,
    FloatList,
    BoolList,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Node {
    Leaf(Leaf),
    Option(Shape),
    Result(Shape, Shape),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    NonOwning,
    Budget,
}

const MAX_NODES: u32 = 24;
const MAX_DEPTH: u32 = 8;
const MAX_WORDS: u32 = 32;

impl Leaf {
    pub fn owns(self) -> bool {
        matches!(
            self,
            Self::Text | Self::IntList | Self::FloatList | Self::BoolList
        )
    }
    fn tag(self) -> u128 {
        match self {
            Self::Int => 1,
            Self::Float => 2,
            Self::Bool => 3,
            Self::String => 4,
            Self::Text => 5,
            Self::IntList => 6,
            Self::FloatList => 7,
            Self::BoolList => 8,
        }
    }
}
impl Shape {
    pub fn leaf(leaf: Leaf) -> Self {
        Self(leaf.tag())
    }
    fn len(self) -> u32 {
        (128 - self.0.leading_zeros()).div_ceil(4)
    }
    fn append(left: Self, right: Self) -> Result<Self, Error> {
        let n = left.len();
        if n + right.len() > MAX_NODES {
            return Err(Error::Budget);
        }
        Ok(Self(left.0 | (right.0 << (4 * n))))
    }
    pub fn option(payload: Self) -> Result<Self, Error> {
        if !payload.owns() {
            return Err(Error::NonOwning);
        }
        Self::append(Self(9), payload)?.bounded()
    }
    pub fn result(ok: Self, err: Self) -> Result<Self, Error> {
        if !ok.owns() && !err.owns() {
            return Err(Error::NonOwning);
        }
        Self::append(Self::append(Self(10), ok)?, err)?.bounded()
    }
    fn bounded(self) -> Result<Self, Error> {
        if self.depth() > MAX_DEPTH || self.stack_words() > MAX_WORDS {
            Err(Error::Budget)
        } else {
            Ok(self)
        }
    }
    // Return the exact length of one validated prefix subtree. Private:
    // the only producers of Shape are leaf/option/result and node decoding.
    fn subtree_len(bits: u128) -> u32 {
        match bits & 15 {
            1..=8 => 1,
            9 => 1 + Self::subtree_len(bits >> 4),
            10 => {
                let left = Self::subtree_len(bits >> 4);
                1 + left + Self::subtree_len(bits >> (4 * (1 + left)))
            }
            _ => unreachable!("private validated affine shape"),
        }
    }
    pub fn node(self) -> Node {
        let leaf = match self.0 & 15 {
            1 => Leaf::Int,
            2 => Leaf::Float,
            3 => Leaf::Bool,
            4 => Leaf::String,
            5 => Leaf::Text,
            6 => Leaf::IntList,
            7 => Leaf::FloatList,
            8 => Leaf::BoolList,
            9 => return Node::Option(Self(self.0 >> 4)),
            10 => {
                let bits = self.0 >> 4;
                let n = 4 * Self::subtree_len(bits);
                return Node::Result(Self(bits & ((1u128 << n) - 1)), Self(bits >> n));
            }
            _ => unreachable!("private validated affine shape"),
        };
        Node::Leaf(leaf)
    }
    pub fn owns(self) -> bool {
        match self.node() {
            Node::Leaf(l) => l.owns(),
            Node::Option(_) | Node::Result(..) => true,
        }
    }
    pub fn depth(self) -> u32 {
        match self.node() {
            Node::Leaf(_) => 1,
            Node::Option(p) => 1 + p.depth(),
            Node::Result(a, b) => 1 + a.depth().max(b.depth()),
        }
    }
    /// Conservative count of eight-byte stack words: leaf values use at
    /// most one word, each variant reserves a word for its tag and a
    /// separate recursively typed field for every possible payload.
    pub fn stack_words(self) -> u32 {
        match self.node() {
            Node::Leaf(_) => 1,
            Node::Option(p) => 1 + p.stack_words(),
            Node::Result(a, b) => 1 + a.stack_words() + b.stack_words(),
        }
    }
    pub fn has_leaf(self, leaf: Leaf) -> bool {
        match self.node() {
            Node::Leaf(l) => l == leaf,
            Node::Option(p) => p.has_leaf(leaf),
            Node::Result(a, b) => a.has_leaf(leaf) || b.has_leaf(leaf),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    #[test]
    fn roundtrip_typed_nested_tree() {
        let t = Shape::leaf(Leaf::Text);
        let i = Shape::leaf(Leaf::Int);
        let list = Shape::leaf(Leaf::FloatList);
        let r = Shape::result(Shape::option(t).unwrap(), list).unwrap();
        let outer = Shape::option(Shape::result(r, i).unwrap()).unwrap();
        assert_eq!(outer.node(), Node::Option(Shape::result(r, i).unwrap()));
        assert_eq!(r.node(), Node::Result(Shape::option(t).unwrap(), list));
        assert_eq!(outer.depth(), 5);
        assert_eq!(outer.stack_words(), 7);
        assert!(outer.has_leaf(Leaf::Text));
        assert!(outer.has_leaf(Leaf::FloatList));
        assert!(!outer.has_leaf(Leaf::BoolList));
    }
    #[test]
    fn every_accepted_small_tree_has_unique_identity() {
        let leaves = [
            Leaf::Int,
            Leaf::Float,
            Leaf::Bool,
            Leaf::String,
            Leaf::Text,
            Leaf::IntList,
            Leaf::FloatList,
            Leaf::BoolList,
        ]
        .map(Shape::leaf);
        let mut payloads = Vec::from(leaves);
        for a in leaves {
            if let Ok(s) = Shape::option(a) {
                payloads.push(s)
            }
            for b in leaves {
                if let Ok(s) = Shape::result(a, b) {
                    payloads.push(s)
                }
            }
        }
        let mut shapes = HashSet::new();
        let mut nodes = HashSet::new();
        for a in payloads.iter().copied() {
            for b in payloads.iter().copied() {
                if let Ok(s) = Shape::result(a, b) {
                    assert!(shapes.insert(s));
                    assert_eq!(s.node(), Node::Result(a, b));
                    assert!(nodes.insert((a, b)));
                }
            }
        }
        assert!(shapes.len() > 2500);
    }
    #[test]
    fn scalar_only_variants_and_budget_rejected() {
        let i = Shape::leaf(Leaf::Int);
        assert_eq!(Shape::option(i), Err(Error::NonOwning));
        assert_eq!(Shape::result(i, i), Err(Error::NonOwning));
        let mut deep = Shape::leaf(Leaf::Text);
        for _ in 1..MAX_DEPTH {
            deep = Shape::option(deep).unwrap();
        }
        assert_eq!(Shape::option(deep), Err(Error::Budget));
        let t = Shape::leaf(Leaf::Text);
        let pair = Shape::result(t, t).unwrap();
        let four = Shape::result(pair, pair).unwrap();
        let eight = Shape::result(four, four).unwrap();
        assert_eq!(Shape::result(eight, eight), Err(Error::Budget));
    }
}
