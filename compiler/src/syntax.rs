use crate::{
    affine_shape::{Leaf, Node, Shape},
    Error, Res,
};
use std::collections::HashMap;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Span {
    pub source: usize,
    pub line: usize,
    pub col: usize,
    pub offset: usize,
}
#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Id(String),
    Int(u64),
    Float(f64),
    Str(String),
    Sym(String),
    Newline,
    Eof,
}
#[derive(Debug, Clone)]
pub struct Tok {
    pub k: Token,
    pub s: Span,
}
pub fn lex(src: &str) -> Res<Vec<Tok>> {
    let mut it = src.char_indices().peekable();
    let (mut line, mut col) = (1, 1);
    let mut out = Vec::new();
    while let Some((offset, c)) = it.next() {
        let s = Span {
            source: 0,
            line,
            col,
            offset,
        };
        col += 1;
        let k = match c {
            ' ' | '\t' | '\r' => continue,
            '\n' => {
                line += 1;
                col = 1;
                Token::Newline
            }
            '/' if it.peek().map(|x| x.1) == Some('/') => {
                for (_, d) in it.by_ref() {
                    if d == '\n' {
                        line += 1;
                        col = 1;
                        out.push(Tok {
                            k: Token::Newline,
                            s,
                        });
                        break;
                    }
                    col += 1;
                }
                continue;
            }
            '"' => {
                let mut val = String::new();
                let mut end = false;
                while let Some((_, d)) = it.next() {
                    col += 1;
                    match d {
                        '"' => {
                            end = true;
                            break;
                        }
                        '\n' | '\0' => {
                            return Err(Error::at("TERN-E0001", s, "newline or NUL in string"))
                        }
                        '\\' => {
                            let (_, e) = it
                                .next()
                                .ok_or_else(|| Error::at("TERN-E0001", s, "unfinished escape"))?;
                            col += 1;
                            val.push(match e {
                                'n' => '\n',
                                'r' => '\r',
                                't' => '\t',
                                '"' => '"',
                                '\\' => '\\',
                                _ => return Err(Error::at("TERN-E0001", s, "unsupported escape")),
                            });
                        }
                        d => val.push(d),
                    }
                }
                if !end {
                    return Err(Error::at("TERN-E0001", s, "unterminated string"));
                }
                Token::Str(val)
            }
            c if c.is_ascii_digit() => {
                let mut val = c.to_string();
                while let Some(&(_, d)) = it.peek() {
                    if d.is_ascii_digit() {
                        val.push(d);
                        it.next();
                        col += 1;
                    } else {
                        break;
                    }
                }
                let mut frac = false;
                if it.peek().map(|x| x.1) == Some('.') {
                    let mut look = it.clone();
                    look.next();
                    if look.peek().is_some_and(|x| x.1.is_ascii_digit()) {
                        frac = true;
                        val.push('.');
                        it.next();
                        col += 1;
                        while it.peek().is_some_and(|x| x.1.is_ascii_digit()) {
                            val.push(it.next().unwrap().1);
                            col += 1;
                        }
                    }
                }
                if frac {
                    Token::Float(
                        val.parse()
                            .map_err(|_| Error::at("TERN-E0002", s, "invalid Float"))?,
                    )
                } else {
                    Token::Int(
                        val.parse()
                            .map_err(|_| Error::at("TERN-E0002", s, "integer out of range"))?,
                    )
                }
            }
            c if c == '_' || c.is_alphabetic() => {
                let mut val = c.to_string();
                while it
                    .peek()
                    .is_some_and(|x| x.1 == '_' || x.1.is_alphanumeric())
                {
                    val.push(it.next().unwrap().1);
                    col += 1;
                }
                Token::Id(val)
            }
            c if "(){}[],:+-*/%!=<>.&|".contains(c) => {
                let mut v = c.to_string();
                if let Some(&(_, d)) = it.peek() {
                    let p = format!("{c}{d}");
                    if [
                        "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "->", "=>", "..", "&&",
                        "||",
                    ]
                    .contains(&p.as_str())
                    {
                        v = p;
                        it.next();
                        col += 1;
                    }
                }
                Token::Sym(v)
            }
            _ => {
                return Err(Error::at(
                    "TERN-E0001",
                    s,
                    format!("unexpected character {c:?}"),
                ))
            }
        };
        out.push(Tok { k, s });
    }
    out.push(Tok {
        k: Token::Eof,
        s: Span {
            source: 0,
            line,
            col,
            offset: src.len(),
        },
    });
    Ok(out)
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ty {
    Text,
    HeapOption(HeapPayload),
    HeapResult(VariantPayload, VariantPayload),
    TextLoan(bool),
    List(Scalar),
    ListLoan(Scalar, bool),
    Response,
    Owned(Scalar),
    Loan(Scalar, bool),
    Option(ValueItem),
    Result(ValueItem, ValueItem),
    Array(ValueItem, usize),
    Record(usize),
    OwnerRecord(usize),
    Int,
    Float,
    Bool,
    String,
    Unit,
}
impl Ty {
    pub fn list_item(self) -> Option<Scalar> {
        match self {
            Self::List(k) | Self::ListLoan(k, _) => Some(k),
            _ => None,
        }
    }
    pub fn heap_owner(self) -> bool {
        matches!(
            self,
            Self::Text
                | Self::List(_)
                | Self::HeapOption(_)
                | Self::HeapResult(..)
                | Self::OwnerRecord(_)
        )
    }
    pub fn heap_variant(self) -> bool {
        matches!(self, Self::HeapOption(_) | Self::HeapResult(..))
    }
    pub fn requires_text(self) -> bool {
        match self {
            Self::Text | Self::TextLoan(..) | Self::OwnerRecord(_) => true,
            Self::HeapOption(p) => p.ty().requires_text(),
            Self::HeapResult(a, b) => [a, b].iter().any(|p| p.ty().requires_text()),
            _ => false,
        }
    }
    pub fn requires_list(self) -> bool {
        match self {
            Self::List(_) | Self::ListLoan(..) | Self::OwnerRecord(_) => true,
            Self::HeapOption(p) => p.ty().requires_list(),
            Self::HeapResult(a, b) => [a, b].iter().any(|p| p.ty().requires_list()),
            _ => false,
        }
    }
    pub fn tagged_heap_variant(self) -> bool {
        matches!(
            self,
            Self::HeapResult(..) | Self::HeapOption(HeapPayload::Nested(_))
        )
    }
    pub fn affine_shape(self) -> Option<Shape> {
        Some(match self {
            Self::Int => Shape::leaf(Leaf::Int),
            Self::Float => Shape::leaf(Leaf::Float),
            Self::Bool => Shape::leaf(Leaf::Bool),
            Self::String => Shape::leaf(Leaf::String),
            Self::Text => Shape::leaf(Leaf::Text),
            Self::List(Scalar::Int) => Shape::leaf(Leaf::IntList),
            Self::List(Scalar::Float) => Shape::leaf(Leaf::FloatList),
            Self::List(Scalar::Bool) => Shape::leaf(Leaf::BoolList),
            Self::HeapOption(p) => Shape::option(p.ty().affine_shape()?).ok()?,
            Self::HeapResult(a, b) => {
                Shape::result(a.ty().affine_shape()?, b.ty().affine_shape()?).ok()?
            }
            _ => return None,
        })
    }
    pub fn heap_loan(self) -> bool {
        matches!(self, Self::TextLoan(_) | Self::ListLoan(..))
    }
    pub fn heap_resource(self) -> bool {
        self.heap_owner() || self.heap_loan()
    }
    pub fn name(self) -> String {
        match self {
            Self::Response => "Response",
            Self::Text => "Text",
            Self::HeapOption(k) => return format!("Option<{}>", k.ty().name()),
            Self::HeapResult(a, b) => {
                return format!("Result<{},{}>", a.ty().name(), b.ty().name())
            }
            Self::List(k) => return format!("List<{}>", k.ty().name()),
            Self::ListLoan(k, m) => {
                return format!("{}ListLoan<{}>", if m { "Mut" } else { "" }, k.ty().name())
            }
            Self::TextLoan(m) => {
                if m {
                    "MutTextLoan"
                } else {
                    "TextLoan"
                }
            }
            Self::Owned(t) => return format!("Owned<{}>", t.ty().name()),
            Self::Loan(t, m) => {
                return format!("{}Loan<{}>", if m { "Mut" } else { "" }, t.ty().name())
            }
            Self::Option(t) => return format!("Option<{}>", t.ty().name()),
            Self::Result(t, e) => return format!("Result<{},{}>", t.ty().name(), e.ty().name()),
            Self::Array(t, n) => return format!("Array<{},{}>", t.ty().name(), n),
            Self::Record(i) => return format!("Struct#{i}"),
            Self::OwnerRecord(i) => return format!("Own<Struct#{i}>"),
            Self::Int => "Int",
            Self::Float => "Float",
            Self::Bool => "Bool",
            Self::String => "String",
            Self::Unit => "Unit",
        }
        .into()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HeapPayload {
    Text,
    List(Scalar),
    Nested(Shape),
}
impl HeapPayload {
    pub fn ty(self) -> Ty {
        match self {
            Self::Text => Ty::Text,
            Self::List(k) => Ty::List(k),
            Self::Nested(shape) => shape_ty(shape),
        }
    }
    pub fn of(t: Ty) -> Option<Self> {
        match t {
            Ty::Text => Some(Self::Text),
            Ty::List(k) => Some(Self::List(k)),
            t if t.heap_variant() => Some(Self::Nested(t.affine_shape()?)),
            _ => None,
        }
    }
}
fn shape_ty(shape: Shape) -> Ty {
    let vp = |p| {
        let t = shape_ty(p);
        if let Some(s) = Scalar::of(t) {
            VariantPayload::Scalar(s)
        } else {
            VariantPayload::Owner(HeapPayload::of(t).expect("owned affine payload"))
        }
    };
    match shape.node() {
        Node::Leaf(l) => match l {
            Leaf::Int => Ty::Int,
            Leaf::Float => Ty::Float,
            Leaf::Bool => Ty::Bool,
            Leaf::String => Ty::String,
            Leaf::Text => Ty::Text,
            Leaf::IntList => Ty::List(Scalar::Int),
            Leaf::FloatList => Ty::List(Scalar::Float),
            Leaf::BoolList => Ty::List(Scalar::Bool),
        },
        Node::Option(p) => {
            Ty::HeapOption(HeapPayload::of(shape_ty(p)).expect("owned option payload"))
        }
        Node::Result(a, b) => Ty::HeapResult(vp(a), vp(b)),
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VariantPayload {
    Owner(HeapPayload),
    Scalar(Scalar),
}
impl VariantPayload {
    pub fn ty(self) -> Ty {
        match self {
            Self::Owner(p) => p.ty(),
            Self::Scalar(s) => s.ty(),
        }
    }
    pub fn owner(self) -> Option<HeapPayload> {
        if let Self::Owner(p) = self {
            Some(p)
        } else {
            None
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scalar {
    Int,
    Float,
    Bool,
    String,
}
impl Scalar {
    pub fn ty(self) -> Ty {
        match self {
            Self::Int => Ty::Int,
            Self::Float => Ty::Float,
            Self::Bool => Ty::Bool,
            Self::String => Ty::String,
        }
    }
    pub fn of(t: Ty) -> Option<Self> {
        match t {
            Ty::Int => Some(Self::Int),
            Ty::Float => Some(Self::Float),
            Ty::Bool => Some(Self::Bool),
            Ty::String => Some(Self::String),
            _ => None,
        }
    }
}
/// Canonical compact prefix tree for nested copyable payloads. The highest
/// set bit is an end sentinel; 3-bit tags are followed by fixed-width
/// record IDs (10 bits) or array lengths (11 bits). No allocation, global
/// interner, pointer, or process-local identity is needed. A subtree must
/// fit at most 63 payload bits. Nominal record IDs are remapped at module
/// merge; compilation-wide record count is bounded before remapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CopyShape(u64);
impl CopyShape {
    fn len(bits: u64) -> u32 {
        63 - bits.leading_zeros()
    }
    fn append(left: u64, right: u64) -> Option<u64> {
        let n = Self::len(left);
        if n + Self::len(right) > 63 {
            return None;
        }
        Some((left ^ (1 << n)) | (right << n))
    }
    fn head(tag: u64, value: usize, width: u32) -> Option<u64> {
        if value >= 1usize << width {
            return None;
        }
        Some(tag | ((value as u64) << 3) | (1 << (3 + width)))
    }
    fn take(bits: &mut u64, n: u32) -> usize {
        let value = (*bits & ((1 << n) - 1)) as usize;
        *bits >>= n;
        value
    }
    fn read(bits: &mut u64) -> Ty {
        match Self::take(bits, 3) {
            0 => Ty::Int,
            1 => Ty::Float,
            2 => Ty::Bool,
            3 => Ty::String,
            4 => Ty::Record(Self::take(bits, 10)),
            5 => {
                let n = Self::take(bits, 11);
                Ty::Array(Self::item(bits), n)
            }
            6 => Ty::Option(Self::item(bits)),
            7 => Ty::Result(Self::item(bits), Self::item(bits)),
            _ => unreachable!(),
        }
    }
    // Only called for structurally valid trees created by ValueItem::of.
    // Preserve the exact canonical prefix bit sequence of each subtree.
    fn item(bits: &mut u64) -> ValueItem {
        let before = *bits;
        let t = Self::read(bits);
        let used = Self::len(before) - Self::len(*bits);
        match t {
            Ty::Record(id) => ValueItem::Record(id),
            t if Scalar::of(t).is_some() => ValueItem::Scalar(Scalar::of(t).unwrap()),
            _ => ValueItem::Nested(Self((before & ((1 << used) - 1)) | (1 << used))),
        }
    }
    fn ty(self) -> Ty {
        let mut bits = self.0;
        let ty = Self::read(&mut bits);
        debug_assert_eq!(bits, 1);
        ty
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ValueItem {
    Scalar(Scalar),
    Record(usize),
    Nested(CopyShape),
}
impl ValueItem {
    fn encode(self) -> Option<u64> {
        match self {
            Self::Scalar(s) => Some(
                8 | match s {
                    Scalar::Int => 0,
                    Scalar::Float => 1,
                    Scalar::Bool => 2,
                    Scalar::String => 3,
                },
            ),
            Self::Record(id) => CopyShape::head(4, id, 10),
            Self::Nested(shape) => Some(shape.0),
        }
    }
    pub fn ty(self) -> Ty {
        match self {
            Self::Scalar(s) => s.ty(),
            Self::Record(id) => Ty::Record(id),
            Self::Nested(shape) => shape.ty(),
        }
    }
    pub fn of(t: Ty) -> Option<Self> {
        let bits = match t {
            Ty::Record(id) => return Some(Self::Record(id)),
            Ty::Array(item, n) => CopyShape::append(CopyShape::head(5, n, 11)?, item.encode()?)?,
            Ty::Option(item) => CopyShape::append(8 | 6, item.encode()?)?,
            Ty::Result(a, b) => {
                CopyShape::append(CopyShape::append(8 | 7, a.encode()?)?, b.encode()?)?
            }
            t => return Scalar::of(t).map(Self::Scalar),
        };
        Some(Self::Nested(CopyShape(bits)))
    }
    pub(crate) fn remap_by(self, ids: &[usize]) -> Option<Self> {
        match self {
            Self::Record(id) => Some(Self::Record(*ids.get(id)?)),
            Self::Nested(shape) => Self::of(shape.ty().remap_by(ids)?),
            scalar => Some(scalar),
        }
    }
    pub fn remap(self, offset: usize) -> Self {
        match self {
            Self::Record(id) => Self::Record(id + offset),
            // Module loader checks the total nominal-record bound first.
            Self::Nested(shape) => Self::of(shape.ty().remap(offset))
                .expect("bounded record remap preserves shape width"),
            s => s,
        }
    }
}
impl Ty {
    pub(crate) fn remap_by(self, ids: &[usize]) -> Option<Self> {
        Some(match self {
            Self::Record(id) => Self::Record(*ids.get(id)?),
            Self::OwnerRecord(id) => Self::OwnerRecord(*ids.get(id)?),
            Self::Array(t, n) => Self::Array(t.remap_by(ids)?, n),
            Self::Option(t) => Self::Option(t.remap_by(ids)?),
            Self::Result(t, e) => Self::Result(t.remap_by(ids)?, e.remap_by(ids)?),
            other => other,
        })
    }
    pub fn remap(self, offset: usize) -> Self {
        match self {
            Self::Record(id) => Self::Record(id + offset),
            Self::OwnerRecord(id) => Self::OwnerRecord(id + offset),
            Self::Array(t, n) => Self::Array(t.remap(offset), n),
            Self::Option(t) => Self::Option(t.remap(offset)),
            Self::Result(a, b) => Self::Result(a.remap(offset), b.remap(offset)),
            t => t,
        }
    }
    pub fn is_aggregate(self) -> bool {
        matches!(
            self,
            Self::Record(_) | Self::Array(..) | Self::Option(_) | Self::Result(..)
        )
    }
    pub fn is_copy_value(self) -> bool {
        Scalar::of(self).is_some() || self.is_aggregate()
    }
}
#[derive(Debug, Clone)]
pub struct RecordDef {
    pub id: usize,
    pub owning: bool,
    pub public: bool,
    pub name: String,
    pub s: Span,
    pub fields: Vec<(String, Ty)>,
}

#[derive(Debug, Clone)]
pub struct Expr {
    pub s: Span,
    pub id: usize,
    pub kind: ExprKind,
}
#[derive(Debug, Clone)]
pub enum ExprKind {
    Int(i64),
    Float(f64),
    Bool(bool),
    Str(String),
    Name(String),
    Unary(String, Box<Expr>),
    Binary(String, Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
    Array(Vec<Expr>),
    Index(Box<Expr>, Box<Expr>),
    Record(String, Vec<(String, Expr)>),
    Field(Box<Expr>, String),
}
#[derive(Debug, Clone)]
pub struct Stmt {
    pub s: Span,
    pub kind: StmtKind,
}
#[derive(Debug, Clone)]
pub enum StmtKind {
    Await(Expr),
    AwaitRecv(String, bool, Option<Ty>, Expr),
    Borrow(String, String, bool, Vec<Stmt>),
    Match(Expr, Vec<MatchArm>),
    Let(String, bool, bool, Option<Ty>, Expr),
    Unpack(Vec<(String, Option<String>)>, Expr),
    Assign(String, String, Expr),
    Expr(Expr),
    Return(Option<Expr>),
    If(Expr, Vec<Stmt>, Vec<Stmt>),
    While(Expr, Vec<Stmt>),
    For(String, Expr, Expr, Vec<Stmt>),
    ForEach(String, Expr, Vec<Stmt>),
    SetIndex(String, Expr, Expr),
    SetField(String, String, Expr),
    SetPlace(String, Vec<PlaceStep>, Expr),
}
#[derive(Debug, Clone)]
pub enum PlaceStep {
    Field(String),
    Index(Expr),
}

#[derive(Debug, Clone)]
pub struct MatchArm {
    pub variant: String,
    pub binding: Option<String>,
    pub body: Vec<Stmt>,
    pub s: Span,
}
#[derive(Debug, Clone)]
pub struct Function {
    pub asynchronous: bool,
    pub public: bool,
    pub s: Span,
    pub name: String,
    pub params: Vec<(String, Option<Ty>)>,
    pub ret: Option<Ty>,
    pub body: Vec<Stmt>,
}
#[derive(Debug, Clone)]
#[allow(clippy::type_complexity)]
pub struct Program {
    pub imports: Vec<Import>,
    pub sources: Vec<String>,
    pub dependencies: Vec<(String, String)>,
    pub records: Vec<RecordDef>,
    pub(crate) record_imports: Vec<RecordImport>,
    pub functions: Vec<Function>,
    pub entry: Vec<Stmt>,
    pub expr_count: usize,
}
#[derive(Debug, Clone)]
pub struct Import {
    pub path: String,
    pub alias: String,
    pub s: Span,
}
#[derive(Debug, Clone)]
pub(crate) struct RecordImport {
    pub id: usize,
    pub alias: String,
    pub name: String,
    pub s: Span,
}
struct Parser {
    v: Vec<Tok>,
    i: usize,
    id: usize,
    depth: usize,
    // Track constructed tree height as well as parser recursion: nested
    // short chains can otherwise create a much deeper left spine.
    expr_depths: Vec<u8>,
    parens: usize,
    records: HashMap<String, usize>,
    owning_records: std::collections::BTreeSet<usize>,
    allow_record_imports: bool,
    record_imports: Vec<RecordImport>,
}
const KEYWORDS: &[&str] = &[
    "fn",
    "let",
    "var",
    "const",
    "if",
    "else",
    "while",
    "for",
    "in",
    "return",
    "true",
    "false",
    "async",
    "await",
    "struct",
    "enum",
    "use",
    "as",
    "match",
    "borrow",
    "mut",
    "pub",
    "component",
    "state",
    "view",
];
impl Parser {
    fn t(&self) -> &Tok {
        &self.v[self.i]
    }
    fn is(&self, s: &str) -> bool {
        matches!(&self.t().k,Token::Id(x)|Token::Sym(x) if x==s)
    }
    fn bump(&mut self) -> Tok {
        let t = self.t().clone();
        if !matches!(t.k, Token::Eof) {
            self.i += 1;
        }
        t
    }
    fn eat(&mut self, s: &str) -> bool {
        if self.is(s) {
            self.bump();
            true
        } else {
            false
        }
    }
    fn expect(&mut self, s: &str) -> Res<()> {
        if self.eat(s) {
            Ok(())
        } else {
            Err(self.err(format!("expected {s}")))
        }
    }
    fn err(&self, m: impl Into<String>) -> Error {
        Error::at("TERN-E0101", self.t().s, m)
    }
    fn nl(&mut self) {
        while self.t().k == Token::Newline {
            self.bump();
        }
    }
    fn sep(&mut self) -> Res<()> {
        if self.t().k == Token::Newline {
            self.nl();
            Ok(())
        } else if self.t().k == Token::Eof || self.is("}") {
            Ok(())
        } else {
            Err(self.err("expected newline"))
        }
    }
    fn ident(&mut self) -> Res<String> {
        let t = self.bump();
        match t.k {
            Token::Id(n) if !KEYWORDS.contains(&n.as_str()) => Ok(n),
            _ => Err(Error::at("TERN-E0101", t.s, "expected identifier")),
        }
    }
    fn ty(&mut self) -> Res<Ty> {
        self.ty_at(0)
    }
    fn ty_at(&mut self, depth: usize) -> Res<Ty> {
        if depth > 12 {
            return Err(Error::at(
                "TERN-E0260",
                self.t().s,
                "type annotation nesting exceeds 12",
            ));
        }
        let t = self.bump();
        let Token::Id(n) = t.k else {
            return Err(Error::at("TERN-E0200", t.s, "expected type"));
        };
        if self.eat(".") {
            if !self.allow_record_imports {
                return Err(Error::at(
                    "TERN-E0200",
                    t.s,
                    "qualified record type requires a resolved project module",
                ));
            }
            let member = self.ident()?;
            let qualified = format!("{n}.{member}");
            if let Some(id) = self.records.get(&qualified) {
                return Ok(Ty::Record(*id));
            }
            let id = self.records.len();
            if id >= 1024 {
                return Err(Error::at(
                    "TERN-E0260",
                    t.s,
                    "module type reference count exceeds 1024",
                ));
            }
            self.records.insert(qualified, id);
            self.record_imports.push(RecordImport {
                id,
                alias: n,
                name: member,
                s: t.s,
            });
            return Ok(Ty::Record(id));
        }
        Ok(match n.as_str() {
            "Int" => Ty::Int,
            "Float" => Ty::Float,
            "Bool" => Ty::Bool,
            "String" => Ty::String,
            "Unit" => Ty::Unit,
            "Response" => Ty::Response,
            "Text" => Ty::Text,
            "List" => {
                self.expect("<")?;
                let kind = match self.ident()?.as_str() {
                    "Int" => Scalar::Int,
                    "Float" => Scalar::Float,
                    "Bool" => Scalar::Bool,
                    _ => {
                        return Err(Error::at(
                            "TERN-E0200",
                            t.s,
                            "List supports Int, Float or Bool",
                        ))
                    }
                };
                self.expect(">")?;
                Ty::List(kind)
            }
            "Ref" | "MutRef" if self.is("<") => {
                self.expect("<")?;
                let inner = self.ty_at(depth + 1)?;
                self.expect(">")?;
                let mutable = n == "MutRef";
                match inner {
                    Ty::Text => Ty::TextLoan(mutable),
                    Ty::List(k) => Ty::ListLoan(k, mutable),
                    _ => {
                        return Err(Error::at(
                            "TERN-E0200",
                            t.s,
                            "Ref/MutRef supports Text or List<Int/Float/Bool> only",
                        ))
                    }
                }
            }
            "Own" => {
                self.expect("<")?;
                let inner = self.ty_at(depth + 1)?;
                self.expect(">")?;
                match inner {
                    Ty::Record(id) | Ty::OwnerRecord(id) => Ty::OwnerRecord(id),
                    _ => {
                        return Err(Error::at(
                            "TERN-E0200",
                            t.s,
                            "Own requires a nominal owning struct",
                        ))
                    }
                }
            }
            "Owned" => {
                self.expect("<")?;
                let t = self.scalar_payload()?;
                self.expect(">")?;
                Ty::Owned(t)
            }
            "Option" => {
                self.expect("<")?;
                let payload = self.result_item(depth + 1)?;
                self.expect(">")?;
                match payload {
                    Ok(a) => Ty::Option(a),
                    Err(p) => {
                        let value = Ty::HeapOption(p);
                        if value.affine_shape().is_none() {
                            return Err(Error::at(
                                "TERN-E0200",
                                t.s,
                                "owning variant exceeds bounded shape budget",
                            ));
                        }
                        value
                    }
                }
            }
            "Result" => {
                self.expect("<")?;
                let a = self.result_item(depth + 1)?;
                self.expect(",")?;
                let b = self.result_item(depth + 1)?;
                self.expect(">")?;
                match (a, b) {
                    (Ok(a), Ok(b)) => Ty::Result(a, b),
                    (a, b) => {
                        let payload = |item| {
                            match item {
                            Ok(ValueItem::Scalar(k))=>Ok(VariantPayload::Scalar(k)),
                            Err(k)=>Ok(VariantPayload::Owner(k)),
                            _=>Err(Error::at("TERN-E0200",t.s,"owning Result payload must be Text, typed List or scalar; nested copyable payloads are forbidden")),
                        }
                        };
                        {
                            let value = Ty::HeapResult(payload(a)?, payload(b)?);
                            if value.affine_shape().is_none() {
                                return Err(Error::at(
                                    "TERN-E0200",
                                    t.s,
                                    "owning variant exceeds bounded shape budget",
                                ));
                            }
                            value
                        }
                    }
                }
            }
            "Array" => {
                self.expect("<")?;
                let elem = self.value_item(depth + 1)?;
                self.expect(",")?;
                let len = self.bump();
                let Token::Int(n) = len.k else {
                    return Err(Error::at("TERN-E0200", len.s, "expected array length"));
                };
                if n > 1024 {
                    return Err(Error::at("TERN-E0200", len.s, "array length exceeds 1024"));
                }
                self.expect(">")?;
                Ty::Array(elem, n as usize)
            }
            _ => {
                let id = *self
                    .records
                    .get(&n)
                    .ok_or_else(|| Error::at("TERN-E0200", t.s, format!("unknown type {n}")))?;
                if self.owning_records.contains(&id) {
                    Ty::OwnerRecord(id)
                } else {
                    Ty::Record(id)
                }
            }
        })
    }
    fn result_item(&mut self, depth: usize) -> Res<Result<ValueItem, HeapPayload>> {
        if matches!(&self.t().k,Token::Id(n) if matches!(n.as_str(),"Text"|"List"|"Option"|"Result"))
        {
            let span = self.t().s;
            let t = self.ty_at(depth)?;
            if let Some(p) = HeapPayload::of(t) {
                return Ok(Err(p));
            }
            ValueItem::of(t).map(Ok).ok_or_else(|| Error::at("TERN-E0200", span,
                "array/variant payload must be bounded copyable type (nested shape at most 63 bits, no owners or loans)"))
        } else {
            Ok(Ok(self.value_item(depth)?))
        }
    }
    fn value_item(&mut self, depth: usize) -> Res<ValueItem> {
        let span = self.t().s;
        if matches!(&self.t().k, Token::Id(n) if matches!(n.as_str(), "Owned" | "Text" | "List" | "Unit" | "Response"))
        {
            return Err(Error::at("TERN-E0200", span, "array/variant payload must be copyable; owners, loans, Unit and Response are forbidden"));
        }
        let t = self.ty_at(depth)?;
        ValueItem::of(t).ok_or_else(|| Error::at("TERN-E0200", span,
            "array/variant payload must be bounded copyable type (nested shape at most 63 bits, no owners or loans)"))
    }
    fn scalar_payload(&mut self) -> Res<Scalar> {
        let t = self.bump();
        let Token::Id(n) = t.k else {
            return Err(Error::at("TERN-E0200", t.s, "expected scalar payload type"));
        };
        match n.as_str() {
            "Int" => Ok(Scalar::Int),
            "Float" => Ok(Scalar::Float),
            "Bool" => Ok(Scalar::Bool),
            "String" => Ok(Scalar::String),
            _ => Err(Error::at("TERN-E0200", t.s, "Owned payload must be scalar")),
        }
    }
    fn record_def(&mut self, public: bool) -> Res<RecordDef> {
        let s = self.t().s;
        let owning = self.eat("own");
        self.expect("struct")?;
        let name = self.ident()?;
        let id = self.records[&name];
        self.expect("{")?;
        self.nl();
        let mut fields = Vec::new();
        while !self.is("}") {
            let field = self.ident()?;
            self.expect(":")?;
            let t = self.ty()?;
            if !owning && !t.is_copy_value() {
                return Err(Error::at("TERN-E0200",s,"struct fields must be copyable value types; heap owners, loans, Unit and Response cannot be fields"));
            }
            if fields.iter().any(|(n, _)| n == &field) {
                return Err(self.err("duplicate field"));
            }
            fields.push((field, t));
            if fields.len() > 128 {
                return Err(self.err("struct field limit exceeded"));
            }
            if self.eat(",") {
                self.nl();
            } else {
                self.sep()?;
            }
        }
        self.expect("}")?;
        if fields.is_empty() {
            return Err(self.err("empty struct not supported"));
        }
        if owning {
            crate::affine_record::Layout::checked(id, &fields).map_err(|_| {
                Error::at(
                    "TERN-E0200",
                    s,
                    "own struct requires bounded scalar/heap owner fields and at least one owner",
                )
            })?;
        }
        Ok(RecordDef {
            id,
            owning,
            public,
            name,
            s,
            fields,
        })
    }
    fn node_depth(&self, s: Span, kind: &ExprKind) -> Res<u8> {
        const MAX_AST_DEPTH: u8 = 96;
        let depth = |e: &Expr| self.expr_depths[e.id];
        let children = match kind {
            ExprKind::Unary(_, e) | ExprKind::Field(e, _) => depth(e),
            ExprKind::Binary(_, a, b) | ExprKind::Index(a, b) => depth(a).max(depth(b)),
            ExprKind::Call(_, args) | ExprKind::Array(args) => {
                args.iter().map(depth).max().unwrap_or(0)
            }
            ExprKind::Record(_, fields) => fields.iter().map(|(_, e)| depth(e)).max().unwrap_or(0),
            ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Bool(_)
            | ExprKind::Str(_)
            | ExprKind::Name(_) => 0,
        };
        if children >= MAX_AST_DEPTH {
            return Err(Error::at(
                "TERN-E0101",
                s,
                "expression tree depth exceeds 96 nodes",
            ));
        }
        Ok(children + 1)
    }
    fn node(&mut self, s: Span, kind: ExprKind) -> Res<Expr> {
        let depth = self.node_depth(s, &kind)?;
        let id = self.id;
        self.id += 1;
        self.expr_depths.push(depth);
        Ok(Expr { s, id, kind })
    }
    fn expr(&mut self, min: u8) -> Res<Expr> {
        self.depth += 1;
        if self.depth > 48 {
            return Err(self.err("expression nesting limit exceeded"));
        }
        let r = self.expr_inner(min);
        self.depth -= 1;
        r
    }
    fn expr_inner(&mut self, min: u8) -> Res<Expr> {
        let t = self.bump();
        let mut left = match t.k {
            Token::Int(v) => {
                let v = i64::try_from(v)
                    .map_err(|_| Error::at("TERN-E0002", t.s, "integer out of range"))?;
                self.node(t.s, ExprKind::Int(v))?
            }
            Token::Float(v) => {
                if !v.is_finite() {
                    return Err(Error::at("TERN-E0002", t.s, "Float literal is not finite"));
                }
                self.node(t.s, ExprKind::Float(v))?
            }
            Token::Str(v) => self.node(t.s, ExprKind::Str(v))?,
            Token::Id(v) if v == "true" || v == "false" => {
                self.node(t.s, ExprKind::Bool(v == "true"))?
            }
            Token::Id(v) if !KEYWORDS.contains(&v.as_str()) => {
                if self.eat("(") {
                    self.parens += 1;
                    self.nl();
                    let mut args = Vec::new();
                    let mut fields = Vec::new();
                    let record = self.records.contains_key(&v);
                    if !self.is(")") {
                        loop {
                            if record {
                                let n = self.ident()?;
                                self.expect(":")?;
                                self.nl();
                                fields.push((n, self.expr(0)?));
                            } else {
                                args.push(self.expr(0)?);
                            }
                            self.nl();
                            if !self.eat(",") {
                                break;
                            }
                            self.nl();
                            if self.is(")") {
                                break;
                            }
                        }
                    }
                    self.expect(")")?;
                    self.parens -= 1;
                    self.node(
                        t.s,
                        if record {
                            ExprKind::Record(v, fields)
                        } else {
                            ExprKind::Call(v, args)
                        },
                    )?
                } else {
                    self.node(t.s, ExprKind::Name(v))?
                }
            }
            Token::Sym(op) if op == "[" => {
                self.parens += 1;
                self.nl();
                let mut elems = Vec::new();
                if !self.is("]") {
                    loop {
                        elems.push(self.expr(0)?);
                        if elems.len() > 1024 {
                            return Err(self.err("array length exceeds 1024"));
                        }
                        self.nl();
                        if !self.eat(",") {
                            break;
                        }
                        self.nl();
                        if self.is("]") {
                            break;
                        }
                    }
                }
                self.expect("]")?;
                self.parens -= 1;
                self.node(t.s, ExprKind::Array(elems))?
            }
            Token::Sym(op) if op == "!" || op == "-" => {
                self.nl();
                if op == "-" && self.t().k == Token::Int(9223372036854775808) {
                    self.bump();
                    self.node(t.s, ExprKind::Int(i64::MIN))?
                } else {
                    let e = self.expr(7)?;
                    self.node(t.s, ExprKind::Unary(op, Box::new(e)))?
                }
            }
            Token::Sym(op) if op == "(" => {
                self.parens += 1;
                self.nl();
                let e = self.expr(0)?;
                self.nl();
                self.expect(")")?;
                self.parens -= 1;
                e
            }
            _ => return Err(Error::at("TERN-E0101", t.s, "expected expression")),
        };
        let mut count = 0;
        loop {
            if self.parens > 0 {
                self.nl();
            }
            if self.is("[") || self.is(".") {
                count += 1;
                if count > 32 {
                    return Err(self.err("postfix chain too long"));
                }
                let s = left.s;
                if self.eat("[") {
                    self.parens += 1;
                    self.nl();
                    let idx = self.expr(0)?;
                    self.nl();
                    self.expect("]")?;
                    self.parens -= 1;
                    left = self.node(s, ExprKind::Index(Box::new(left), Box::new(idx)))?;
                } else {
                    self.expect(".")?;
                    let field = self.ident()?;
                    if self.eat("(") {
                        let ExprKind::Name(module) = left.kind else {
                            return Err(self.err("qualified calls require a module alias"));
                        };
                        // The previously created Name node is not a runtime expression; reuse its id.
                        let id = left.id;
                        self.parens += 1;
                        self.nl();
                        let mut args = Vec::new();
                        let mut fields = Vec::new();
                        let record = self.allow_record_imports
                            && matches!(&self.t().k,Token::Id(n) if !KEYWORDS.contains(&n.as_str()))
                            && matches!(self.v.get(self.i+1).map(|t| &t.k),Some(Token::Sym(sym)) if sym==":");
                        if !self.is(")") {
                            loop {
                                if record {
                                    let n = self.ident()?;
                                    self.expect(":")?;
                                    self.nl();
                                    fields.push((n, self.expr(0)?));
                                } else {
                                    args.push(self.expr(0)?);
                                }
                                self.nl();
                                if !self.eat(",") {
                                    break;
                                }
                                self.nl();
                                if self.is(")") {
                                    break;
                                }
                            }
                        }
                        self.expect(")")?;
                        self.parens -= 1;
                        let name = format!("{module}.{field}");
                        let kind = if record {
                            ExprKind::Record(name, fields)
                        } else {
                            ExprKind::Call(name, args)
                        };
                        self.expr_depths[id] = self.node_depth(s, &kind)?;
                        left = Expr { s, id, kind };
                    } else {
                        left = self.node(s, ExprKind::Field(Box::new(left), field))?;
                    }
                }
                continue;
            }
            let Token::Sym(op) = &self.t().k else { break };
            let prec = match op.as_str() {
                "||" => 1,
                "&&" => 2,
                "==" | "!=" => 3,
                "<" | "<=" | ">" | ">=" => 4,
                "+" | "-" => 5,
                "*" | "/" | "%" => 6,
                _ => 0,
            };
            if prec == 0 || prec < min {
                break;
            }
            count += 1;
            if count > 32 {
                return Err(self.err("operator chain exceeds alpha compiler limit"));
            }
            let op = op.clone();
            self.bump();
            self.nl();
            let right = self.expr(prec + 1)?;
            let s = left.s;
            left = self.node(s, ExprKind::Binary(op, Box::new(left), Box::new(right)))?;
        }
        Ok(left)
    }
    fn block(&mut self) -> Res<Vec<Stmt>> {
        self.depth += 1;
        if self.depth > 48 {
            return Err(self.err("block nesting limit exceeded"));
        }
        self.expect("{")?;
        self.nl();
        let mut v = Vec::new();
        while !self.is("}") {
            if self.t().k == Token::Eof {
                return Err(self.err("unclosed block"));
            }
            v.push(self.stmt()?);
            self.sep()?;
        }
        self.bump();
        self.depth -= 1;
        Ok(v)
    }
    fn aggregate_assignment(&self) -> bool {
        if !matches!(&self.t().k,Token::Id(n) if !KEYWORDS.contains(&n.as_str())) {
            return false;
        }
        let sym = |i: usize, val: &str| matches!(self.v.get(i).map(|t|&t.k),Some(Token::Sym(x)) if x==val);
        let mut i = self.i + 1;
        let mut count = 0;
        while count < 32 {
            if sym(i, ".") {
                if !matches!(self.v.get(i + 1).map(|t| &t.k), Some(Token::Id(_))) {
                    return false;
                }
                i += 2;
                count += 1;
            } else if sym(i, "[") {
                let mut depth = 1usize;
                i += 1;
                while i < self.v.len() && depth != 0 {
                    if sym(i, "[") {
                        depth += 1
                    } else if sym(i, "]") {
                        depth -= 1
                    }
                    if matches!(self.v[i].k, Token::Eof) {
                        return false;
                    }
                    i += 1;
                }
                if depth != 0 {
                    return false;
                }
                count += 1;
            } else {
                break;
            }
        }
        count > 0 && sym(i, "=")
    }
    fn stmt(&mut self) -> Res<Stmt> {
        let s = self.t().s;
        let kind = if self.is("let")
            && matches!(self.v.get(self.i+1).map(|t|&t.k),Some(Token::Sym(s)) if s=="{")
        {
            self.expect("let")?;
            self.expect("{")?;
            self.nl();
            let mut bindings = Vec::new();
            loop {
                let name = self.ident()?;
                let alias = if self.eat(":") {
                    self.ident()?
                } else {
                    name.clone()
                };
                let alias = if alias == "_" { None } else { Some(alias) };
                bindings.push((name, alias));
                if bindings.len() > 16 {
                    return Err(self.err("own struct unpack exceeds field limit"));
                }
                self.nl();
                if !self.eat(",") {
                    break;
                }
                self.nl();
                if self.is("}") {
                    break;
                }
            }
            self.expect("}")?;
            self.expect("=")?;
            self.nl();
            StmtKind::Unpack(bindings, self.expr(0)?)
        } else if self.is("let") || self.is("var") || self.is("const") {
            let mutable = self.is("var");
            let constant = self.is("const");
            self.bump();
            let n = self.ident()?;
            let ty = if self.eat(":") {
                Some(self.ty()?)
            } else {
                None
            };
            self.expect("=")?;
            self.nl();
            if self.eat("await") {
                if constant {
                    return Err(self.err("const cannot await"));
                }
                StmtKind::AwaitRecv(n, mutable, ty, self.expr(0)?)
            } else {
                StmtKind::Let(n, mutable, constant, ty, self.expr(0)?)
            }
        } else if self.eat("await") {
            StmtKind::Await(self.expr(0)?)
        } else if self.eat("return") {
            StmtKind::Return(
                if self.t().k == Token::Newline || self.is("}") || self.t().k == Token::Eof {
                    None
                } else {
                    Some(self.expr(0)?)
                },
            )
        } else if self.eat("borrow") {
            let mutable = self.eat("mut");
            let owner = self.ident()?;
            self.expect("as")?;
            let alias = self.ident()?;
            let body = self.block()?;
            StmtKind::Borrow(owner, alias, mutable, body)
        } else if self.eat("match") {
            self.depth += 1;
            if self.depth > 48 {
                return Err(self.err("match nesting limit exceeded"));
            }
            let v = self.expr(0)?;
            self.expect("{")?;
            self.nl();
            let mut arms = Vec::new();
            while !self.is("}") {
                let s = self.t().s;
                let variant = self.ident()?;
                if !["Some", "None", "Ok", "Err"].contains(&variant.as_str()) {
                    return Err(self.err("expected Some, None, Ok or Err pattern"));
                }
                let binding = if variant == "None" {
                    if self.eat("(") {
                        self.expect(")")?;
                    }
                    None
                } else {
                    self.expect("(")?;
                    let n = self.ident()?;
                    self.expect(")")?;
                    Some(n)
                };
                self.expect("=>")?;
                self.nl();
                let body = if self.is("{") {
                    self.block()?
                } else {
                    vec![self.stmt()?]
                };
                arms.push(MatchArm {
                    variant,
                    binding,
                    body,
                    s,
                });
                if arms.len() > 2 {
                    return Err(self.err("match allows two exhaustive variant arms"));
                }
                if self.eat(",") {
                    self.nl();
                } else {
                    self.sep()?;
                }
            }
            self.expect("}")?;
            self.depth -= 1;
            StmtKind::Match(v, arms)
        } else if self.eat("if") {
            let c = self.expr(0)?;
            let a = self.block()?;
            let pos = self.i;
            self.nl();
            let b = if self.eat("else") {
                self.block()?
            } else {
                self.i = pos;
                Vec::new()
            };
            StmtKind::If(c, a, b)
        } else if self.eat("while") {
            let c = self.expr(0)?;
            StmtKind::While(c, self.block()?)
        } else if self.eat("for") {
            let n = self.ident()?;
            self.expect("in")?;
            let a = self.expr(0)?;
            if self.eat("..") {
                let b = self.expr(0)?;
                StmtKind::For(n, a, b, self.block()?)
            } else {
                StmtKind::ForEach(n, a, self.block()?)
            }
        } else if self.aggregate_assignment() {
            let n = self.ident()?;
            let mut steps = Vec::new();
            while self.is("[") || self.is(".") {
                if self.eat("[") {
                    self.parens += 1;
                    self.nl();
                    let i = self.expr(0)?;
                    self.nl();
                    self.expect("]")?;
                    self.parens -= 1;
                    steps.push(PlaceStep::Index(i));
                } else {
                    self.expect(".")?;
                    steps.push(PlaceStep::Field(self.ident()?));
                }
                if steps.len() > 32 {
                    return Err(self.err("aggregate assignment path exceeds 32 steps"));
                }
            }
            self.expect("=")?;
            self.nl();
            let value = self.expr(0)?;
            if steps.len() == 1 {
                match steps.pop().unwrap() {
                    PlaceStep::Index(i) => StmtKind::SetIndex(n, i, value),
                    PlaceStep::Field(f) => StmtKind::SetField(n, f, value),
                }
            } else {
                StmtKind::SetPlace(n, steps, value)
            }
        } else if matches!(&self.t().k,Token::Id(n) if !KEYWORDS.contains(&n.as_str()))
            && matches!(self.v.get(self.i+1).map(|t| &t.k),Some(Token::Sym(x)) if ["=","+=","-=","*=","/="].contains(&x.as_str()))
        {
            let n = self.ident()?;
            let Token::Sym(op) = self.bump().k else {
                unreachable!()
            };
            self.nl();
            StmtKind::Assign(n, op, self.expr(0)?)
        } else {
            StmtKind::Expr(self.expr(0)?)
        };
        Ok(Stmt { s, kind })
    }
    fn import(&mut self) -> Res<Import> {
        let s = self.t().s;
        self.expect("use")?;
        let mut parts = vec![self.ident()?];
        while self.eat(".") {
            parts.push(self.ident()?);
            if parts.len() > 8 {
                return Err(self.err("module path too deep"));
            }
        }
        let alias = if self.eat("as") {
            self.ident()?
        } else {
            parts.last().unwrap().clone()
        };
        Ok(Import {
            path: parts.join("."),
            alias,
            s,
        })
    }
    fn function(&mut self, public: bool, asynchronous: bool) -> Res<Function> {
        let s = self.t().s;
        self.expect("fn")?;
        let name = self.ident()?;
        self.expect("(")?;
        self.nl();
        let mut params = Vec::new();
        if !self.is(")") {
            loop {
                let n = self.ident()?;
                let ty = if self.eat(":") {
                    Some(self.ty()?)
                } else {
                    None
                };
                params.push((n, ty));
                self.nl();
                if !self.eat(",") {
                    break;
                }
                self.nl();
                if self.is(")") {
                    break;
                }
            }
        }
        self.expect(")")?;
        let ret = if self.eat("->") {
            Some(self.ty()?)
        } else {
            None
        };
        let body = if self.eat("=") {
            self.nl();
            vec![Stmt {
                s,
                kind: StmtKind::Return(Some(self.expr(0)?)),
            }]
        } else {
            self.block()?
        };
        Ok(Function {
            asynchronous,
            public,
            s,
            name,
            params,
            ret,
            body,
        })
    }
}
pub fn parse(src: &str) -> Res<Program> {
    parse_internal(src, false)
}
pub(crate) fn parse_project_module(src: &str) -> Res<Program> {
    parse_internal(src, true)
}
fn parse_internal(src: &str, allow_record_imports: bool) -> Res<Program> {
    let tokens = lex(src)?;
    let mut records = HashMap::new();
    let mut owning_records = std::collections::BTreeSet::new();
    let mut depth = 0usize;
    for (i, t) in tokens.iter().enumerate() {
        if let Token::Sym(x) = &t.k {
            if x == "{" {
                depth += 1;
            } else if x == "}" {
                depth = depth.saturating_sub(1);
            }
        }
        if depth == 0 && matches!(&t.k,Token::Id(x) if x=="struct") {
            if let Some(Tok {
                k: Token::Id(n), s, ..
            }) = tokens.get(i + 1)
            {
                if records.contains_key(n)
                    || [
                        "Int", "Float", "Bool", "String", "Unit", "Array", "Option", "Result",
                        "Response", "Text", "List", "Owned", "Own", "Some", "None", "Ok", "Err",
                        "own", "move", "read", "write", "assert", "print", "len",
                    ]
                    .contains(&n.as_str())
                {
                    return Err(Error::at(
                        "TERN-E0203",
                        *s,
                        "duplicate or reserved struct name",
                    ));
                }
                if records.len() >= 1024 {
                    return Err(Error::at(
                        "TERN-E0260",
                        *s,
                        "program exceeds 1024 nominal records",
                    ));
                }
                let id = records.len();
                if i > 0 && matches!(&tokens[i-1].k,Token::Id(x) if x=="own") {
                    owning_records.insert(id);
                }
                records.insert(n.clone(), id);
            }
        }
    }
    let mut p = Parser {
        v: tokens,
        i: 0,
        id: 0,
        depth: 0,
        expr_depths: Vec::new(),
        parens: 0,
        records,
        owning_records,
        allow_record_imports,
        record_imports: Vec::new(),
    };
    let mut defs = Vec::new();
    let mut imports = Vec::new();
    let mut functions = Vec::new();
    let mut entry = Vec::new();
    p.nl();
    while p.t().k != Token::Eof {
        if p.is("use") {
            imports.push(p.import()?);
        } else if p.eat("async") {
            functions.push(p.function(false, true)?);
        } else if p.is("fn") {
            functions.push(p.function(false, false)?);
        } else if p.eat("pub") {
            if p.is("fn") {
                functions.push(p.function(true, false)?);
            } else if p.is("struct")
                || (p.is("own")
                    && matches!(p.v.get(p.i+1).map(|t|&t.k),Some(Token::Id(n)) if n=="struct"))
            {
                defs.push(p.record_def(true)?);
            } else {
                return Err(p.err("pub requires fn or struct"));
            }
        } else if p.is("struct")
            || (p.is("own")
                && matches!(p.v.get(p.i+1).map(|t|&t.k),Some(Token::Id(n)) if n=="struct"))
        {
            defs.push(p.record_def(false)?);
        } else {
            entry.push(p.stmt()?)
        }
        p.sep()?;
    }
    Ok(Program {
        imports,
        sources: Vec::new(),
        dependencies: Vec::new(),
        records: defs,
        record_imports: p.record_imports,
        functions,
        entry,
        expr_count: p.id,
    })
}

#[cfg(test)]
mod compact_shape_tests {
    use super::*;

    #[test]
    fn nested_shape_identity_roundtrip_remap_and_bound() {
        let leaf = ValueItem::Record(0);
        let row = Ty::Array(leaf, 1024);
        let optional = Ty::Option(ValueItem::of(row).unwrap());
        let t = Ty::Result(
            ValueItem::of(optional).unwrap(),
            ValueItem::of(Ty::Array(ValueItem::Scalar(Scalar::Bool), 0)).unwrap(),
        );
        assert_eq!(ValueItem::of(t).unwrap().ty(), t);
        assert_ne!(
            ValueItem::of(t).unwrap(),
            ValueItem::of(t.remap(1)).unwrap()
        );
        assert_eq!(ValueItem::of(t).unwrap().remap(1023).ty(), t.remap(1023));
        assert_ne!(
            ValueItem::of(Ty::Array(ValueItem::Scalar(Scalar::Int), 1)),
            ValueItem::of(Ty::Array(ValueItem::Scalar(Scalar::Int), 0))
        );
        assert_ne!(
            ValueItem::of(Ty::Option(ValueItem::Scalar(Scalar::Bool))),
            ValueItem::of(Ty::Option(ValueItem::Scalar(Scalar::Int)))
        );
        assert!(ValueItem::of(Ty::Text).is_none());
        assert!(ValueItem::of(Ty::Owned(Scalar::Int)).is_none());
        let mut v = ValueItem::Scalar(Scalar::Int);
        // 20 nested Option tags + one scalar tag = 63 bits exactly.
        for _ in 0..20 {
            let ty = Ty::Option(v);
            v = ValueItem::of(ty).unwrap();
            assert_eq!(v.ty(), ty);
        }
        assert!(ValueItem::of(Ty::Option(v)).is_none());
        // The compact representation keeps the prior 64-bit host enum size.
        #[cfg(target_pointer_width = "64")]
        assert_eq!(std::mem::size_of::<ValueItem>(), 16);
    }
}
