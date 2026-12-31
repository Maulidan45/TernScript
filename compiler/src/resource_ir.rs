//! LLVM-independent typed resource instruction lowering for Text expressions.
//! The native backend consumes this plan. Whole-program control-flow MIR and
//! generalized resource cleanup lowering remain future work.
use crate::{json_string as q, semantic::Analysis, syntax::*, Error, Res};
use std::collections::BTreeMap;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextOp {
    Create,
    FromInt,
    FromBool,
    ParseInt,
    ParseFloat,
    ParseBool,
    Trim,
    Clone,
    Move,
    Bytes,
    Chars,
    Equals,
    Append,
    Print,
    Contains,
    Find,
    Slice,
    Concat,
    AppendText,
    Replace,
    JsonValid,
    JsonExists,
    JsonIsNull,
    JsonGetInt,
    JsonGetFloat,
    JsonGetBool,
    JsonGetText,
    JsonSize,
    JsonQuote,
    FsReadText,
    IoArgCount,
    IoArg,
    IoReadStdin,
    DbBindText,
    PgBindText,
    DbBindIntText,
    PgBindIntText,
    DbQueryText,
    PgQueryText,
    DbQueryTextInt,
    PgQueryTextInt,
    DbQueryTextOwned,
    PgQueryTextOwned,
    UiReadText,
    UiSetText,
    Live,
    ListNew,
    ListFloat,
    ListBool,
    ListClone,
    ListLen,
    ListGet,
    ListSet,
    ListPush,
    ListPop,
    ListClear,
    ListLive,
    ListMove,
    ListTryGet,
    ListTryPop,
}
impl TextOp {
    pub fn name(self) -> &'static str {
        match self {
            Self::Create => "new",
            Self::FromInt => "from_int",
            Self::FromBool => "from_bool",
            Self::ParseInt => "parse_int",
            Self::ParseFloat => "parse_float",
            Self::ParseBool => "parse_bool",
            Self::Trim => "trim",
            Self::Clone => "clone",
            Self::Move => "move",
            Self::Bytes => "bytes",
            Self::Chars => "chars",
            Self::Equals => "equals",
            Self::Append => "append",
            Self::Print => "print",
            Self::Contains => "contains",
            Self::Find => "find",
            Self::Slice => "slice",
            Self::Concat => "concat",
            Self::AppendText => "append_text",
            Self::Replace => "replace",
            Self::IoArgCount => "io.arg_count",
            Self::IoArg => "io.arg",
            Self::IoReadStdin => "io.read_stdin",
            Self::JsonValid => "json.valid",
            Self::JsonExists => "json.exists",
            Self::JsonIsNull => "json.is_null",
            Self::JsonGetInt => "json.get_int",
            Self::JsonGetFloat => "json.get_float",
            Self::JsonGetBool => "json.get_bool",
            Self::JsonGetText => "json.get_text",
            Self::JsonSize => "json.size",
            Self::JsonQuote => "json.quote",
            Self::FsReadText => "fs.read_text",
            Self::DbBindText => "db.bind_text_owned",
            Self::PgBindText => "db.pg_bind_text_owned",
            Self::DbBindIntText => "db.bind_int_text",
            Self::PgBindIntText => "db.pg_bind_int_text",
            Self::DbQueryText => "db.query_text",
            Self::PgQueryText => "db.pg_query_text",
            Self::DbQueryTextInt => "db.query_text_int",
            Self::PgQueryTextInt => "db.pg_query_text_int",
            Self::DbQueryTextOwned => "db.query_text_owned",
            Self::PgQueryTextOwned => "db.pg_query_text_owned",
            Self::UiReadText => "ui.read_text",
            Self::UiSetText => "ui.set_text_owned",
            Self::Live => "live",
            Self::ListNew => "collections.list",
            Self::ListFloat => "collections.floats",
            Self::ListBool => "collections.bools",
            Self::ListClone => "collections.clone",
            Self::ListLen => "collections.len",
            Self::ListGet => "collections.get",
            Self::ListSet => "collections.set",
            Self::ListPush => "collections.push",
            Self::ListPop => "collections.pop",
            Self::ListClear => "collections.clear",
            Self::ListLive => "collections.live",
            Self::ListMove => "collections.move",
            Self::ListTryGet => "collections.try_get",
            Self::ListTryPop => "collections.try_pop",
        }
    }
    pub fn list_op(self) -> bool {
        self.name().starts_with("collections.")
    }
    pub fn constructor(self) -> Option<Scalar> {
        match self {
            Self::ListNew => Some(Scalar::Int),
            Self::ListFloat => Some(Scalar::Float),
            Self::ListBool => Some(Scalar::Bool),
            _ => None,
        }
    }
    pub fn symbol(self) -> String {
        if let Some(op) = self.name().strip_prefix("collections.") {
            format!("tern_list_{op}")
        } else if let Some(op) = self.name().strip_prefix("json.") {
            format!("tern_json_{op}")
        } else if let Some(op) = self.name().strip_prefix("io.") {
            format!("tern_io_{op}")
        } else if let Some(op) = self.name().strip_prefix("fs.") {
            format!("tern_fs_{op}")
        } else if let Some(op) = self.name().strip_prefix("db.") {
            format!("tern_db_{op}")
        } else if let Some(op) = self.name().strip_prefix("ui.") {
            format!("tern_ui_{op}")
        } else {
            format!("tern_text_{}", self.name())
        }
    }
}
#[derive(Debug, Clone)]
pub struct TextInstr {
    pub op: TextOp,
    pub operands: Vec<(usize, Ty)>,
    pub result: Ty,
}
#[derive(Default, Debug)]
pub struct TextPlan(pub BTreeMap<usize, TextInstr>);
impl TextPlan {
    fn valid_list(op: TextOp, operands: &[(usize, Ty)], result: Ty) -> bool {
        if let Some(k) = op.constructor() {
            return result == Ty::List(k)
                && operands.len() <= 1024
                && operands.iter().all(|(_, t)| *t == k.ty());
        }
        if op == TextOp::ListLive {
            return operands.is_empty() && result == Ty::Int;
        }
        let Some((_, owner)) = operands.first() else {
            return false;
        };
        let Some(k) = owner.list_item() else {
            return false;
        };
        if k == Scalar::String {
            return false;
        }
        let values = operands.iter().skip(1).map(|(_, t)| *t).collect::<Vec<_>>();
        let mutable = matches!(owner, Ty::List(_) | Ty::ListLoan(_, true));
        let opt = Ty::Option(ValueItem::Scalar(k));
        match op {
            TextOp::ListMove => *owner == Ty::List(k) && values.is_empty() && result == Ty::List(k),
            TextOp::ListClone => values.is_empty() && result == Ty::List(k),
            TextOp::ListLen => values.is_empty() && result == Ty::Int,
            TextOp::ListGet => values == [Ty::Int] && result == k.ty(),
            TextOp::ListTryGet => values == [Ty::Int] && result == opt,
            TextOp::ListPush => mutable && values == [k.ty()] && result == Ty::Unit,
            TextOp::ListSet => mutable && values == [Ty::Int, k.ty()] && result == Ty::Unit,
            TextOp::ListPop => mutable && values.is_empty() && result == k.ty(),
            TextOp::ListTryPop => mutable && values.is_empty() && result == opt,
            TextOp::ListClear => mutable && values.is_empty() && result == Ty::Unit,
            _ => false,
        }
    }
    fn expr(&mut self, e: &Expr, a: &Analysis) -> Res<()> {
        match &e.kind {
            ExprKind::Call(n, args) => {
                for arg in args {
                    self.expr(arg, a)?;
                }
                let op = match n.as_str() {
                    "std.text.new" => TextOp::Create,
                    "std.text.from_int" => TextOp::FromInt,
                    "std.text.from_bool" => TextOp::FromBool,
                    "std.text.parse_int" => TextOp::ParseInt,
                    "std.text.parse_float" => TextOp::ParseFloat,
                    "std.text.parse_bool" => TextOp::ParseBool,
                    "std.text.trim" => TextOp::Trim,
                    "std.text.clone" => TextOp::Clone,
                    "std.text.bytes" => TextOp::Bytes,
                    "std.text.chars" => TextOp::Chars,
                    "std.text.equals" => TextOp::Equals,
                    "std.text.append" => TextOp::Append,
                    "std.text.print" => TextOp::Print,
                    "std.text.contains" => TextOp::Contains,
                    "std.text.find" => TextOp::Find,
                    "std.text.slice" => TextOp::Slice,
                    "std.text.concat" => TextOp::Concat,
                    "std.text.append_text" => TextOp::AppendText,
                    "std.text.replace" => TextOp::Replace,
                    "std.io.arg_count" => TextOp::IoArgCount,
                    "std.io.arg" => TextOp::IoArg,
                    "std.io.read_stdin" => TextOp::IoReadStdin,
                    "std.json.valid" => TextOp::JsonValid,
                    "std.json.exists" => TextOp::JsonExists,
                    "std.json.is_null" => TextOp::JsonIsNull,
                    "std.json.get_int" => TextOp::JsonGetInt,
                    "std.json.get_float" => TextOp::JsonGetFloat,
                    "std.json.get_bool" => TextOp::JsonGetBool,
                    "std.json.get_text" => TextOp::JsonGetText,
                    "std.json.size" => TextOp::JsonSize,
                    "std.json.quote" => TextOp::JsonQuote,
                    "std.fs.read_text" => TextOp::FsReadText,
                    "std.db.bind_text_owned" => TextOp::DbBindText,
                    "std.db.pg_bind_text_owned" => TextOp::PgBindText,
                    "std.db.bind_int_text" => TextOp::DbBindIntText,
                    "std.db.pg_bind_int_text" => TextOp::PgBindIntText,
                    "std.db.query_text" => TextOp::DbQueryText,
                    "std.db.pg_query_text" => TextOp::PgQueryText,
                    "std.db.query_text_int" => TextOp::DbQueryTextInt,
                    "std.db.pg_query_text_int" => TextOp::PgQueryTextInt,
                    "std.db.query_text_owned" => TextOp::DbQueryTextOwned,
                    "std.db.pg_query_text_owned" => TextOp::PgQueryTextOwned,
                    "std.ui.read_text" => TextOp::UiReadText,
                    "std.ui.set_text_owned" => TextOp::UiSetText,
                    "std.text.live" => TextOp::Live,
                    "move" if a.expr[e.id] == Ty::Text => TextOp::Move,
                    "move" if matches!(a.expr[e.id], Ty::List(_)) => TextOp::ListMove,
                    "std.collections.list" => TextOp::ListNew,
                    "std.collections.floats" => TextOp::ListFloat,
                    "std.collections.bools" => TextOp::ListBool,
                    "std.collections.clone" => TextOp::ListClone,
                    "std.collections.len" => TextOp::ListLen,
                    "std.collections.get" => TextOp::ListGet,
                    "std.collections.try_get" => TextOp::ListTryGet,
                    "std.collections.try_pop" => TextOp::ListTryPop,
                    "len"
                        if args
                            .first()
                            .is_some_and(|arg| a.expr[arg.id].list_item().is_some()) =>
                    {
                        TextOp::ListLen
                    }
                    "std.collections.set" => TextOp::ListSet,
                    "std.collections.push" => TextOp::ListPush,
                    "std.collections.pop" => TextOp::ListPop,
                    "std.collections.clear" => TextOp::ListClear,
                    "std.collections.live" => TextOp::ListLive,
                    _ => return Ok(()),
                };
                let operands = args
                    .iter()
                    .map(|arg| (arg.id, a.expr[arg.id]))
                    .collect::<Vec<_>>();
                let valid = if op.list_op() {
                    Self::valid_list(op, &operands, a.expr[e.id])
                } else {
                    matches!(
                        (op, operands.as_slice(), a.expr[e.id]),
                        (
                            TextOp::Create | TextOp::FsReadText,
                            [(_, Ty::String)],
                            Ty::Text
                        ) | (TextOp::Move, [(_, Ty::Text)], Ty::Text)
                            | (TextOp::UiReadText, [(_, Ty::String)], Ty::Text)
                            | (
                                TextOp::UiSetText,
                                [(_, Ty::String), (_, Ty::Text | Ty::TextLoan(_))],
                                Ty::Unit
                            )
                            | (TextOp::Live | TextOp::IoArgCount, [], Ty::Int)
                            | (TextOp::IoArg, [(_, Ty::Int)], Ty::Text)
                            | (TextOp::IoReadStdin, [], Ty::Text)
                            | (
                                TextOp::JsonValid,
                                [(_, Ty::Text | Ty::TextLoan(_))],
                                Ty::Bool
                            )
                            | (
                                TextOp::JsonQuote,
                                [(_, Ty::Text | Ty::TextLoan(_))],
                                Ty::Text
                            )
                            | (
                                TextOp::JsonExists | TextOp::JsonIsNull | TextOp::JsonGetBool,
                                [(_, Ty::Text | Ty::TextLoan(_)), (_, Ty::String)],
                                Ty::Bool
                            )
                            | (
                                TextOp::JsonGetInt | TextOp::JsonSize,
                                [(_, Ty::Text | Ty::TextLoan(_)), (_, Ty::String)],
                                Ty::Int
                            )
                            | (
                                TextOp::JsonGetFloat,
                                [(_, Ty::Text | Ty::TextLoan(_)), (_, Ty::String)],
                                Ty::Float
                            )
                            | (
                                TextOp::JsonGetText,
                                [(_, Ty::Text | Ty::TextLoan(_)), (_, Ty::String)],
                                Ty::Text
                            )
                            | (
                                TextOp::Clone | TextOp::Trim,
                                [(_, Ty::Text | Ty::TextLoan(_))],
                                Ty::Text
                            )
                            | (TextOp::FromInt, [(_, Ty::Int)], Ty::Text)
                            | (TextOp::FromBool, [(_, Ty::Bool)], Ty::Text)
                            | (
                                TextOp::ParseInt,
                                [(_, Ty::Text | Ty::TextLoan(_))],
                                Ty::Option(ValueItem::Scalar(Scalar::Int))
                            )
                            | (
                                TextOp::ParseFloat,
                                [(_, Ty::Text | Ty::TextLoan(_))],
                                Ty::Option(ValueItem::Scalar(Scalar::Float))
                            )
                            | (
                                TextOp::ParseBool,
                                [(_, Ty::Text | Ty::TextLoan(_))],
                                Ty::Option(ValueItem::Scalar(Scalar::Bool))
                            )
                            | (
                                TextOp::Bytes | TextOp::Chars,
                                [(_, Ty::Text | Ty::TextLoan(_))],
                                Ty::Int
                            )
                            | (TextOp::Print, [(_, Ty::Text | Ty::TextLoan(_))], Ty::Unit)
                            | (
                                TextOp::Equals | TextOp::Contains,
                                [(_, Ty::Text | Ty::TextLoan(_)), (_, Ty::String)],
                                Ty::Bool,
                            )
                            | (
                                TextOp::Find,
                                [(_, Ty::Text | Ty::TextLoan(_)), (_, Ty::String)],
                                Ty::Int
                            )
                            | (
                                TextOp::Slice,
                                [(_, Ty::Text | Ty::TextLoan(_)), (_, Ty::Int), (_, Ty::Int)],
                                Ty::Text
                            )
                            | (
                                TextOp::Concat,
                                [
                                    (_, Ty::Text | Ty::TextLoan(_)),
                                    (_, Ty::Text | Ty::TextLoan(_))
                                ],
                                Ty::Text
                            )
                            | (
                                TextOp::AppendText,
                                [
                                    (_, Ty::Text | Ty::TextLoan(true)),
                                    (_, Ty::Text | Ty::TextLoan(_))
                                ],
                                Ty::Unit
                            )
                            | (
                                TextOp::Replace,
                                [
                                    (_, Ty::Text | Ty::TextLoan(_)),
                                    (_, Ty::String),
                                    (_, Ty::String)
                                ],
                                Ty::Text
                            )
                            | (
                                TextOp::DbBindText | TextOp::PgBindText,
                                [(_, Ty::String), (_, Ty::Text | Ty::TextLoan(_))],
                                Ty::Int
                            )
                            | (
                                TextOp::DbBindIntText | TextOp::PgBindIntText,
                                [
                                    (_, Ty::String),
                                    (_, Ty::Int),
                                    (_, Ty::Text | Ty::TextLoan(_))
                                ],
                                Ty::Int
                            )
                            | (
                                TextOp::DbQueryText | TextOp::PgQueryText,
                                [(_, Ty::String)],
                                Ty::Text
                            )
                            | (
                                TextOp::DbQueryTextInt | TextOp::PgQueryTextInt,
                                [(_, Ty::String), (_, Ty::Int)],
                                Ty::Text
                            )
                            | (
                                TextOp::DbQueryTextOwned | TextOp::PgQueryTextOwned,
                                [(_, Ty::String), (_, Ty::Text | Ty::TextLoan(_))],
                                Ty::Text
                            )
                            | (
                                TextOp::Append,
                                [(_, Ty::Text | Ty::TextLoan(true)), (_, Ty::String)],
                                Ty::Unit,
                            )
                    )
                };
                if !valid {
                    return Err(Error::at(
                        "TERN-E0212",
                        e.s,
                        "invalid typed Text resource instruction",
                    ));
                }
                self.0.insert(
                    e.id,
                    TextInstr {
                        op,
                        operands,
                        result: a.expr[e.id],
                    },
                );
            }
            ExprKind::Unary(_, x) | ExprKind::Field(x, _) => self.expr(x, a)?,
            ExprKind::Index(x, y) if a.expr[x.id].list_item().is_some() => {
                self.expr(x, a)?;
                self.expr(y, a)?;
                if !matches!(x.kind, ExprKind::Name(_))
                    || Some(a.expr[e.id]) != a.expr[x.id].list_item().map(Scalar::ty)
                    || a.expr[y.id] != Ty::Int
                {
                    return Err(Error::at(
                        "TERN-E0212",
                        e.s,
                        "invalid typed list index instruction",
                    ));
                }
                self.0.insert(
                    e.id,
                    TextInstr {
                        op: TextOp::ListGet,
                        operands: vec![(x.id, a.expr[x.id]), (y.id, Ty::Int)],
                        result: a.expr[e.id],
                    },
                );
            }
            ExprKind::Binary(_, x, y) | ExprKind::Index(x, y) => {
                self.expr(x, a)?;
                self.expr(y, a)?;
            }
            ExprKind::Array(xs) => {
                for x in xs {
                    self.expr(x, a)?
                }
            }
            ExprKind::Record(_, xs) => {
                for (_, x) in xs {
                    self.expr(x, a)?
                }
            }
            _ => {}
        }
        Ok(())
    }
    fn block(&mut self, b: &[Stmt], a: &Analysis) -> Res<()> {
        for st in b {
            match &st.kind {
                StmtKind::Let(_, _, _, _, e)
                | StmtKind::Unpack(_, e)
                | StmtKind::Assign(_, _, e)
                | StmtKind::Expr(e)
                | StmtKind::SetField(_, _, e)
                | StmtKind::Await(e)
                | StmtKind::AwaitRecv(_, _, _, e) => self.expr(e, a)?,
                StmtKind::SetPlace(_, steps, e) => {
                    for step in steps {
                        if let PlaceStep::Index(i) = step {
                            self.expr(i, a)?
                        }
                    }
                    self.expr(e, a)?;
                }
                StmtKind::SetIndex(_, i, e) => {
                    self.expr(i, a)?;
                    self.expr(e, a)?;
                }
                StmtKind::Return(Some(e)) => self.expr(e, a)?,
                StmtKind::Return(None) => {}
                StmtKind::If(e, x, y) => {
                    self.expr(e, a)?;
                    self.block(x, a)?;
                    self.block(y, a)?;
                }
                StmtKind::Match(e, arms) => {
                    self.expr(e, a)?;
                    for arm in arms {
                        self.block(&arm.body, a)?;
                    }
                }
                StmtKind::Borrow(_, _, _, x) => self.block(x, a)?,
                StmtKind::For(_, x, y, b) => {
                    self.expr(x, a)?;
                    self.expr(y, a)?;
                    self.block(b, a)?;
                }
                StmtKind::ForEach(_, e, x) | StmtKind::While(e, x) => {
                    self.expr(e, a)?;
                    self.block(x, a)?;
                }
            }
        }
        Ok(())
    }
    pub fn lower(p: &Program, a: &Analysis) -> Res<Self> {
        let mut out = Self::default();
        for f in &p.functions {
            out.block(&f.body, a)?;
        }
        out.block(&p.entry, a)?;
        Ok(out)
    }
    pub fn json(&self) -> String {
        format!(
            "[{}]",
            self.0
                .iter()
                .map(|(id, i)| format!(
                    "{{\"expression\":{id},\"op\":{},\"result\":{},\"operands\":[{}]}}",
                    q(i.op.name()),
                    q(&i.result.name()),
                    i.operands
                        .iter()
                        .map(|(id, t)| format!("{{\"expression\":{id},\"type\":{}}}", q(&t.name())))
                        .collect::<Vec<_>>()
                        .join(",")
                ))
                .collect::<Vec<_>>()
                .join(",")
        )
    }
}
