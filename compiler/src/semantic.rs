use crate::{syntax::*, Error, Res};
use std::collections::HashMap;
const INT: u8 = 1;
const FLOAT: u8 = 2;
const BOOL: u8 = 4;
const STR: u8 = 8;
const UNIT: u8 = 16;
const SCALAR: u8 = INT | FLOAT | BOOL | STR;
const AGG: u8 = 32;
const RECORD: u8 = 64;
const COPY_AGG: u8 = 128;
const ITEM: u8 = SCALAR | RECORD | COPY_AGG;
const VALUE: u8 = ITEM | AGG;
const ALL: u8 = VALUE | UNIT;
fn mask(t: Ty) -> u8 {
    match t {
        Ty::Int => INT,
        Ty::Float => FLOAT,
        Ty::Bool => BOOL,
        Ty::String => STR,
        Ty::Unit => UNIT,
        Ty::Record(..) => RECORD,
        Ty::Array(..) | Ty::Option(..) | Ty::Result(..) => COPY_AGG,
        Ty::Response
        | Ty::Text
        | Ty::HeapOption(_)
        | Ty::HeapResult(..)
        | Ty::OwnerRecord(_)
        | Ty::TextLoan(..)
        | Ty::List(_)
        | Ty::ListLoan(..)
        | Ty::Owned(..)
        | Ty::Loan(..) => AGG,
    }
}
fn decode(m: u8) -> Option<Ty> {
    match m {
        INT => Some(Ty::Int),
        FLOAT => Some(Ty::Float),
        BOOL => Some(Ty::Bool),
        STR => Some(Ty::String),
        UNIT => Some(Ty::Unit),
        _ => None,
    }
}
#[derive(Debug, Clone)]
pub struct Sig {
    pub args: Vec<Ty>,
    pub ret: Ty,
}
#[derive(Debug)]
pub struct Analysis {
    pub api: bool,
    pub api_sites: std::collections::BTreeMap<usize, crate::client_api::Site>,
    pub api_metadata: Option<String>,
    pub contracts: std::collections::BTreeMap<usize, crate::contracts::Contract>,
    pub text: bool,
    pub fs_read: bool,
    pub process_args: bool,
    pub stdin_read: bool,
    pub json_query: bool,
    pub list: bool,
    pub task: bool,
    pub http: bool,
    pub db: bool,
    pub ui: bool,
    pub events: Vec<String>,
    pub int_events: Vec<String>,
    pub expr: Vec<Ty>,
    pub funcs: HashMap<String, Sig>,
    pub own_records: HashMap<usize, crate::affine_record::Layout>,
}
#[derive(Clone)]
struct RawSig {
    args: Vec<usize>,
    ret: usize,
}
#[derive(Clone, Copy)]
struct Binding {
    v: usize,
    mutable: bool,
}
#[derive(Clone, Copy, Debug)]
enum Domain {
    Text,
    HeapOption(HeapPayload),
    HeapResult(VariantPayload, VariantPayload),
    TextLoan(bool),
    List(Scalar),
    ListLoan(Scalar, bool),
    Response,
    Mask(u8),
    Array(usize, usize),
    Record(usize),
    OwnerRecord(usize),
    Owned(usize),
    Loan(usize, bool),
    Option(usize),
    Result(usize, usize),
}
struct Checker {
    api: bool,
    api_pending: Vec<crate::client_api::Pending>,
    json_sites: Vec<crate::contracts::PendingContract>,
    transactions: Vec<(String, Span)>,
    text: bool,
    fs_read: bool,
    process_args: bool,
    stdin_read: bool,
    json_query: bool,
    list: bool,
    task: bool,
    async_names: std::collections::HashSet<String>,
    http: bool,
    db: bool,
    ui: bool,
    events: std::collections::BTreeSet<String>,
    int_events: std::collections::BTreeSet<String>,
    p: Vec<usize>,
    m: Vec<Domain>,
    records: HashMap<usize, RecordDef>,
    spans: Vec<Span>,
    funcs: HashMap<String, RawSig>,
    scopes: Vec<HashMap<String, Binding>>,
    ret: Option<usize>,
}
impl Checker {
    fn fresh(&mut self, s: Span) -> usize {
        let v = self.p.len();
        self.p.push(v);
        self.m.push(Domain::Mask(ALL));
        self.spans.push(s);
        v
    }
    fn root(&mut self, v: usize) -> usize {
        let mut r = v;
        while self.p[r] != r {
            r = self.p[r];
        }
        let mut u = v;
        while self.p[u] != u {
            let n = self.p[u];
            self.p[u] = r;
            u = n;
        }
        r
    }
    fn mismatch(s: Span) -> Error {
        Error::at("TERN-E0201", s, "type mismatch or invalid operand")
    }
    fn narrow(&mut self, v: usize, m: u8, s: Span) -> Res<()> {
        let r = self.root(v);
        match self.m[r] {
            Domain::Mask(old) => {
                let n = old & m;
                if n == 0 {
                    return Err(Self::mismatch(s));
                }
                self.m[r] = Domain::Mask(n);
            }
            d if m & Self::domain_mask(d) != 0 => {}
            _ => return Err(Self::mismatch(s)),
        }
        Ok(())
    }
    fn domain_mask(d: Domain) -> u8 {
        match d {
            Domain::Mask(m) => m,
            Domain::Record(_) => RECORD,
            Domain::Array(..) | Domain::Option(..) | Domain::Result(..) => COPY_AGG,
            _ => AGG,
        }
    }
    fn children(d: Domain) -> [Option<usize>; 2] {
        match d {
            Domain::Array(_, e) | Domain::Option(e) | Domain::Owned(e) | Domain::Loan(e, _) => {
                [Some(e), None]
            }
            Domain::Result(a, b) => [Some(a), Some(b)],
            _ => [None, None],
        }
    }
    // Before unioning shaped variables, reject an ancestor/descendant merge.
    // Iterative traversal and a node budget prevent cyclic or excessive
    // inferred type graphs from exhausting the compiler stack.
    fn occurs(&mut self, root: usize, target: usize, s: Span) -> Res<bool> {
        let children = Self::children(self.m[root]);
        if children[0].is_none() {
            return Ok(false);
        }
        let mut pending = children.into_iter().flatten().collect::<Vec<_>>();
        let mut seen = std::collections::HashSet::new();
        while let Some(v) = pending.pop() {
            let r = self.root(v);
            if r == target {
                return Ok(true);
            }
            if seen.insert(r) {
                if seen.len() > 8192 {
                    return Err(Error::at(
                        "TERN-E0260",
                        s,
                        "inferred type graph exceeds node budget",
                    ));
                }
                pending.extend(Self::children(self.m[r]).into_iter().flatten());
            }
        }
        Ok(false)
    }
    fn unify(&mut self, a: usize, b: usize, s: Span) -> Res<()> {
        self.unify_at(a, b, s, 0)
    }
    fn unify_at(&mut self, a: usize, b: usize, s: Span, depth: usize) -> Res<()> {
        if depth > 12 {
            return Err(Error::at(
                "TERN-E0260",
                s,
                "inferred type nesting exceeds 12",
            ));
        }
        let (a, b) = (self.root(a), self.root(b));
        if a == b {
            return Ok(());
        }
        if self.occurs(a, b, s)? || self.occurs(b, a, s)? {
            return Err(Error::at(
                "TERN-E0201",
                s,
                "recursive inferred by-value type",
            ));
        }
        let d = match (self.m[a], self.m[b]) {
            (Domain::Mask(a), Domain::Mask(b)) if a & b != 0 => Domain::Mask(a & b),
            (
                Domain::Mask(m),
                d @ (Domain::Array(..)
                | Domain::Record(..)
                | Domain::OwnerRecord(..)
                | Domain::Option(..)
                | Domain::Result(..)
                | Domain::Owned(..)
                | Domain::Loan(..)
                | Domain::Text
                | Domain::HeapOption(_)
                | Domain::HeapResult(..)
                | Domain::TextLoan(..)
                | Domain::List(_)
                | Domain::ListLoan(..)
                | Domain::Response),
            )
            | (
                d @ (Domain::Array(..)
                | Domain::Record(..)
                | Domain::OwnerRecord(..)
                | Domain::Option(..)
                | Domain::Result(..)
                | Domain::Owned(..)
                | Domain::Loan(..)
                | Domain::Text
                | Domain::HeapOption(_)
                | Domain::HeapResult(..)
                | Domain::TextLoan(..)
                | Domain::List(_)
                | Domain::ListLoan(..)
                | Domain::Response),
                Domain::Mask(m),
            ) if m & Self::domain_mask(d) != 0 => d,
            (Domain::Array(na, ea), Domain::Array(nb, eb)) if na == nb => {
                self.unify_at(ea, eb, s, depth + 1)?;
                Domain::Array(na, ea)
            }
            (Domain::Response, Domain::Response) => Domain::Response,
            (Domain::Text, Domain::Text) => Domain::Text,
            (Domain::HeapOption(a), Domain::HeapOption(b)) if a == b => Domain::HeapOption(a),
            (Domain::HeapResult(a, b), Domain::HeapResult(c, d)) if a == c && b == d => {
                Domain::HeapResult(a, b)
            }
            (Domain::List(a), Domain::List(b)) if a == b => Domain::List(a),
            (Domain::ListLoan(a, m), Domain::ListLoan(b, n)) if a == b && m == n => {
                Domain::ListLoan(a, m)
            }
            (Domain::TextLoan(a), Domain::TextLoan(b)) if a == b => Domain::TextLoan(a),
            (Domain::Record(a), Domain::Record(b)) if a == b => Domain::Record(a),
            (Domain::OwnerRecord(a), Domain::OwnerRecord(b)) if a == b => Domain::OwnerRecord(a),
            (Domain::Owned(a), Domain::Owned(b)) => {
                self.unify_at(a, b, s, depth + 1)?;
                Domain::Owned(a)
            }
            (Domain::Loan(a, m), Domain::Loan(b, n)) if m == n => {
                self.unify_at(a, b, s, depth + 1)?;
                Domain::Loan(a, m)
            }
            (Domain::Option(a), Domain::Option(b)) => {
                self.unify_at(a, b, s, depth + 1)?;
                Domain::Option(a)
            }
            (Domain::Result(a, e), Domain::Result(b, f)) => {
                self.unify_at(a, b, s, depth + 1)?;
                self.unify_at(e, f, s, depth + 1)?;
                Domain::Result(a, e)
            }
            _ => return Err(Self::mismatch(s)),
        };
        self.p[b] = a;
        self.m[a] = d;
        Ok(())
    }
    fn shape(&mut self, v: usize, d: Domain, s: Span) -> Res<()> {
        let n = self.fresh(s);
        self.m[n] = d;
        self.unify(v, n, s)
    }
    fn annotation(&mut self, v: usize, t: Ty, s: Span) -> Res<()> {
        match t {
            Ty::Array(t, n) => {
                let elem = self.fresh(s);
                self.annotation(elem, t.ty(), s)?;
                self.shape(v, Domain::Array(n, elem), s)
            }
            Ty::Record(i) => {
                if self.records.get(&i).is_some_and(|r| r.owning) {
                    return Err(Error::at(
                        "TERN-E0200",
                        s,
                        "owning record requires Own<...> for qualified types",
                    ));
                }
                self.shape(v, Domain::Record(i), s)
            }
            Ty::OwnerRecord(i) => {
                if !self.records.get(&i).is_some_and(|r| r.owning) {
                    return Err(Error::at(
                        "TERN-E0200",
                        s,
                        "Own annotation requires an own struct",
                    ));
                }
                self.shape(v, Domain::OwnerRecord(i), s)
            }
            Ty::Response => self.shape(v, Domain::Response, s),
            Ty::Text => self.shape(v, Domain::Text, s),
            Ty::HeapOption(k) => self.shape(v, Domain::HeapOption(k), s),
            Ty::HeapResult(a, b) => self.shape(v, Domain::HeapResult(a, b), s),
            Ty::List(k) => self.shape(v, Domain::List(k), s),
            Ty::Owned(t) => {
                let a = self.fresh(s);
                self.narrow(a, mask(t.ty()), s)?;
                self.shape(v, Domain::Owned(a), s)
            }
            Ty::Loan(..) | Ty::TextLoan(..) | Ty::ListLoan(..) => Err(Error::at(
                "TERN-E0211",
                s,
                "loans are lexical and cannot be annotated",
            )),
            Ty::Option(t) => {
                let a = self.fresh(s);
                self.annotation(a, t.ty(), s)?;
                self.shape(v, Domain::Option(a), s)
            }
            Ty::Result(t, e) => {
                let a = self.fresh(s);
                let b = self.fresh(s);
                self.annotation(a, t.ty(), s)?;
                self.annotation(b, e.ty(), s)?;
                self.shape(v, Domain::Result(a, b), s)
            }
            t => self.narrow(v, mask(t), s),
        }
    }
    fn array_elem(&mut self, v: usize, s: Span) -> Res<usize> {
        let r = self.root(v);
        match self.m[r] {
            Domain::Array(_, e) => Ok(e),
            _ => Err(Error::at(
                "TERN-E0209",
                s,
                "expected known fixed array type; annotate array parameters",
            )),
        }
    }
    fn record_field(&mut self, v: usize, f: &str, s: Span) -> Res<Ty> {
        let r = self.root(v);
        let Domain::Record(id) = self.m[r] else {
            return Err(Error::at(
                "TERN-E0209",
                s,
                "expected known struct type; annotate struct parameters",
            ));
        };
        self.records[&id]
            .fields
            .iter()
            .find(|(n, _)| n == f)
            .map(|(_, t)| *t)
            .ok_or_else(|| Error::at("TERN-E0202", s, format!("unknown field {f}")))
    }
    fn binding(&self, n: &str, s: Span) -> Res<Binding> {
        self.scopes
            .iter()
            .rev()
            .find_map(|x| x.get(n))
            .copied()
            .ok_or_else(|| Error::at("TERN-E0202", s, format!("unknown name {n}")))
    }
    fn bind(&mut self, n: &str, v: usize, mutable: bool, s: Span) -> Res<()> {
        if self.scopes.iter().any(|x| x.contains_key(n)) {
            return Err(Error::at(
                "TERN-E0203",
                s,
                format!("duplicate or shadowed name {n}"),
            ));
        }
        self.scopes
            .last_mut()
            .unwrap()
            .insert(n.into(), Binding { v, mutable });
        Ok(())
    }
    fn expr(&mut self, e: &Expr) -> Res<usize> {
        let v = e.id;
        self.spans[v] = e.s;
        match &e.kind {
            ExprKind::Int(_) => self.narrow(v, INT, e.s)?,
            ExprKind::Float(_) => self.narrow(v, FLOAT, e.s)?,
            ExprKind::Bool(_) => self.narrow(v, BOOL, e.s)?,
            ExprKind::Str(_) => self.narrow(v, STR, e.s)?,
            ExprKind::Name(n) => {
                let b = self.binding(n, e.s)?;
                self.unify(v, b.v, e.s)?
            }
            ExprKind::Unary(op, a) => {
                let a = self.expr(a)?;
                self.narrow(a, if op == "!" { BOOL } else { INT | FLOAT }, e.s)?;
                self.unify(v, a, e.s)?
            }
            ExprKind::Binary(op, a, b) => {
                let a = self.expr(a)?;
                let b = self.expr(b)?;
                self.unify(a, b, e.s)?;
                match op.as_str() {
                    "+" | "-" | "*" | "/" => {
                        self.narrow(a, INT | FLOAT, e.s)?;
                        self.unify(v, a, e.s)?
                    }
                    "%" => {
                        self.narrow(a, INT, e.s)?;
                        self.unify(v, a, e.s)?
                    }
                    "<" | ">" | "<=" | ">=" => {
                        self.narrow(a, INT | FLOAT, e.s)?;
                        self.narrow(v, BOOL, e.s)?
                    }
                    "==" | "!=" => {
                        self.narrow(a, INT | FLOAT | BOOL | STR, e.s)?;
                        self.narrow(v, BOOL, e.s)?
                    }
                    "&&" | "||" => {
                        self.narrow(a, BOOL, e.s)?;
                        self.narrow(v, BOOL, e.s)?
                    }
                    _ => unreachable!(),
                }
            }
            ExprKind::Array(es) => {
                let elem = self.fresh(e.s);
                self.narrow(elem, ITEM, e.s)?;
                for x in es {
                    let a = self.expr(x)?;
                    self.unify(elem, a, e.s)?;
                }
                self.shape(v, Domain::Array(es.len(), elem), e.s)?;
            }
            ExprKind::Index(base, i) => {
                let a = self.expr(base)?;
                let i = self.expr(i)?;
                self.narrow(i, INT, e.s)?;
                let root = self.root(a);
                if let Domain::List(k) | Domain::ListLoan(k, _) = self.m[root] {
                    if !matches!(base.kind, ExprKind::Name(_)) {
                        return Err(Error::at(
                            "TERN-E0211",
                            e.s,
                            "list indexing requires a named owner or loan",
                        ));
                    }
                    self.list = true;
                    self.narrow(v, mask(k.ty()), e.s)?;
                } else {
                    let elem = self.array_elem(a, e.s)?;
                    self.unify(v, elem, e.s)?;
                }
            }
            ExprKind::Record(n, args) => {
                let d = self
                    .records
                    .values()
                    .find(|d| &d.name == n)
                    .cloned()
                    .ok_or_else(|| Error::at("TERN-E0202", e.s, "unknown struct"))?;
                if args.len() != d.fields.len() {
                    return Err(Error::at(
                        "TERN-E0204",
                        e.s,
                        "constructor requires every field exactly once",
                    ));
                }
                let mut seen = std::collections::HashSet::new();
                for (field, expr) in args {
                    if !seen.insert(field) {
                        return Err(Error::at("TERN-E0203", e.s, "duplicate constructor field"));
                    }
                    let f = d.fields.iter().find(|(n, _)| n == field).ok_or_else(|| {
                        Error::at("TERN-E0202", e.s, format!("unknown field {field}"))
                    })?;
                    if f.1.heap_variant() {
                        self.annotation(expr.id, f.1, e.s)?;
                    }
                    let a = self.expr(expr)?;
                    self.annotation(a, f.1, e.s)?;
                }
                self.shape(
                    v,
                    if d.owning {
                        Domain::OwnerRecord(d.id)
                    } else {
                        Domain::Record(d.id)
                    },
                    e.s,
                )?;
            }
            ExprKind::Field(a, f) => {
                let a = self.expr(a)?;
                let t = self.record_field(a, f, e.s)?;
                self.annotation(v, t, e.s)?;
            }
            ExprKind::Call(n, args) => return self.expr_call(e, v, n, args),
        }
        Ok(v)
    }
    // Avoid reserving the large intrinsic dispatch frame for every scalar
    // expression. This matters on bounded compiler threads and Wasm stacks.
    #[inline(never)]
    fn expr_call(&mut self, e: &Expr, v: usize, n: &str, args: &[Expr]) -> Res<usize> {
        if let Some((begin, stride)) = crate::async_check::group_shape(n) {
            self.check_call_task_group(e, v, n, args, begin, stride)
        } else if [
            "std.task.sleep",
            "std.task.send",
            "std.task.recv",
            "std.task.recv_for",
            "std.task.send_for",
            "std.fs.read_int_for",
        ]
        .contains(&n)
        {
            self.check_call_task_await(e, v, n, args)
        } else if n == "assert" {
            self.check_call_assert(e, v, n, args)
        } else if ["own", "move", "read", "write"].contains(&n) {
            self.check_call_stack_owner(e, v, n, args)
        } else if ["Some", "None", "Ok", "Err"].contains(&n) {
            self.check_call_sum(e, v, n, args)
        } else if let Some(op) = n.strip_prefix("std.collections.") {
            self.check_call_collections(e, v, n, args, op)
        } else if let Some(op) = n.strip_prefix("std.json.") {
            self.check_call_json(e, v, n, args, op)
        } else if let Some(op) = n.strip_prefix("std.io.") {
            self.check_call_io(e, v, n, args, op)
        } else if n == "std.fs.read_text" {
            self.check_call_fs_read(e, v, n, args)
        } else if let Some(op) = n.strip_prefix("std.text.") {
            self.check_call_text(e, v, n, args, op)
        } else if [
            "std.db.bind_text_owned",
            "std.db.bind_int_text",
            "std.db.query_text",
            "std.db.query_text_int",
            "std.db.query_text_owned",
            "std.db.pg_bind_text_owned",
            "std.db.pg_bind_int_text",
            "std.db.pg_query_text",
            "std.db.pg_query_text_int",
            "std.db.pg_query_text_owned",
        ]
        .contains(&n)
        {
            self.check_call_db_text(e, v, n, args)
        } else if n == "std.db.transaction" {
            self.check_call_transaction(e, v, n, args)
        } else if let Some(op) = n.strip_prefix("std.db.") {
            self.check_call_db(e, v, n, args, op)
        } else if [
            "std.http.response",
            "std.http.json",
            "std.http.json_int",
            "std.http.json_object_int",
        ]
        .contains(&n)
        {
            self.check_call_response(e, v, n, args)
        } else if matches!(
            n,
            "std.http.serve_routes"
                | "std.http.serve_routes_auth"
                | "std.http.serve_routes_tls"
                | "std.http.serve_routes_tls_auth"
                | "std.http.serve_routes_tls_users"
        ) {
            self.check_call_http_routes(e, v, n, args)
        } else if [
            "std.http.serve_json",
            "std.http.serve_json_post",
            "std.http.serve_json_text",
            "std.http.serve_json_text_post",
        ]
        .contains(&n)
        {
            self.check_call_http_json(e, v, n, args)
        } else if n == "std.http.serve_api" {
            self.check_call_http_api(e, v, n, args)
        } else if n == "std.http.serve_route" {
            self.check_call_http_route(e, v, n, args)
        } else if n == "std.http.serve" {
            self.check_call_http_legacy(e, v, n, args)
        } else if let Some(op) = n.strip_prefix("std.api.") {
            self.check_call_client_api(e, v, n, args, op)
        } else if let Some(op) = n.strip_prefix("std.ui.") {
            self.check_call_ui(e, v, n, args, op)
        } else if let Some(op) = n.strip_prefix("std.math.") {
            self.check_call_math(e, v, n, args, op)
        } else if n == "len" {
            self.check_call_len(e, v, n, args)
        } else if n == "print" {
            self.check_call_print(e, v, n, args)
        } else {
            self.check_call_user(e, v, n, args)
        }
    }
    #[inline(never)]
    fn check_call_task_group(
        &mut self,
        e: &Expr,
        v: usize,
        _n: &str,
        args: &[Expr],
        begin: usize,
        stride: usize,
    ) -> Res<usize> {
        self.task = true;
        let count = args.len().saturating_sub(begin);
        if count == 0 || count % stride != 0 || count / stride > 64 {
            return Err(Error::at(
                            "TERN-E0220",
                            e.s,
                            "task group requires 1..64 async functions (each followed by Int context for run_int)",
                        ));
        }
        if begin == 1 {
            let t = self.expr(&args[0])?;
            self.narrow(t, INT, e.s)?;
        }
        for item in args[begin..].chunks_exact(stride) {
            let arg = &item[0];
            let ExprKind::Name(f) = &arg.kind else {
                return Err(Error::at("TERN-E0220", e.s, "expected named async task"));
            };
            if !self.async_names.contains(f) || self.funcs[f].args.len() != stride - 1 {
                return Err(Error::at(
                    "TERN-E0220",
                    e.s,
                    "task must be declared async fn with matching context arity",
                ));
            }
            self.spans[arg.id] = arg.s;
            self.narrow(arg.id, UNIT, arg.s)?;
            if stride == 2 {
                let t = self.expr(&item[1])?;
                self.narrow(t, INT, item[1].s)?;
            }
        }
        self.narrow(v, INT, e.s)?;
        Ok(v)
    }
    #[inline(never)]
    fn check_call_task_await(
        &mut self,
        e: &Expr,
        _v: usize,
        _n: &str,
        _args: &[Expr],
    ) -> Res<usize> {
        Err(Error::at(
            "TERN-E0220",
            e.s,
            "task operation must be awaited directly in async function",
        ))
    }
    #[inline(never)]
    fn check_call_assert(&mut self, e: &Expr, v: usize, _n: &str, args: &[Expr]) -> Res<usize> {
        if args.len() != 1 {
            return Err(Error::at("TERN-E0204", e.s, "assert expects one Boolean"));
        }
        let a = self.expr(&args[0])?;
        self.narrow(a, BOOL, e.s)?;
        self.narrow(v, UNIT, e.s)?;
        Ok(v)
    }
    #[inline(never)]
    fn check_call_stack_owner(&mut self, e: &Expr, v: usize, n: &str, args: &[Expr]) -> Res<usize> {
        let count = if n == "write" { 2 } else { 1 };
        if args.len() != count {
            return Err(Error::at(
                "TERN-E0204",
                e.s,
                "incorrect ownership builtin arity",
            ));
        }
        let a = self.expr(&args[0])?;
        if n == "own" {
            self.narrow(a, SCALAR, e.s)?;
            self.shape(v, Domain::Owned(a), e.s)?;
        } else {
            let ExprKind::Name(name) = &args[0].kind else {
                return Err(Error::at(
                    "TERN-E0211",
                    e.s,
                    "ownership operation needs a named cell or loan",
                ));
            };
            let b = self.binding(name, e.s)?;
            let root = self.root(a);
            if n == "move"
                && matches!(
                    self.m[root],
                    Domain::Text
                        | Domain::List(_)
                        | Domain::HeapOption(_)
                        | Domain::HeapResult(..)
                        | Domain::OwnerRecord(_)
                )
            {
                self.unify(v, a, e.s)?;
                return Ok(v);
            }
            let (payload, loan) = match self.m[root] {
                Domain::Owned(p) => (p, None),
                Domain::Loan(p, m) => (p, Some(m)),
                _ => {
                    return Err(Error::at(
                        "TERN-E0211",
                        e.s,
                        "expected known Owned<T> cell or lexical loan; annotate parameters",
                    ))
                }
            };
            match n {
                "move" => {
                    if loan.is_some() {
                        return Err(Error::at("TERN-E0211", e.s, "cannot move a loan"));
                    }
                    self.unify(v, a, e.s)?;
                }
                "read" => self.unify(v, payload, e.s)?,
                "write" => {
                    if !loan.unwrap_or(b.mutable) {
                        return Err(Error::at(
                            "TERN-E0206",
                            e.s,
                            "write requires mutable owner or mutable loan",
                        ));
                    }
                    let value = self.expr(&args[1])?;
                    self.unify(value, payload, e.s)?;
                    self.narrow(v, UNIT, e.s)?;
                }
                _ => unreachable!(),
            }
        }
        Ok(v)
    }
    #[inline(never)]
    fn check_call_sum(&mut self, e: &Expr, v: usize, n: &str, args: &[Expr]) -> Res<usize> {
        let count = usize::from(n != "None");
        if args.len() != count {
            return Err(Error::at(
                "TERN-E0204",
                e.s,
                "incorrect variant constructor arity",
            ));
        }
        let root = self.root(v);
        if let Domain::HeapResult(a, b) = self.m[root] {
            let payload = match n {
                "Ok" => a,
                "Err" => b,
                _ => return Err(Self::mismatch(e.s)),
            };
            if payload.ty().heap_variant() {
                self.annotation(args[0].id, payload.ty(), e.s)?;
            }
            let x = self.expr(&args[0])?;
            self.annotation(x, payload.ty(), e.s)?;
            return Ok(v);
        }
        if let Domain::HeapOption(payload) = self.m[root] {
            if !matches!(n, "Some" | "None") {
                return Err(Self::mismatch(e.s));
            }
            if n == "Some" {
                if payload.ty().heap_variant() {
                    self.annotation(args[0].id, payload.ty(), e.s)?;
                }
                let a = self.expr(&args[0])?;
                self.annotation(a, payload.ty(), e.s)?;
            }
            return Ok(v);
        }
        let a = self.fresh(e.s);
        self.narrow(a, ITEM, e.s)?;
        if n == "Some" || n == "None" {
            if n == "Some" {
                let x = self.expr(&args[0])?;
                self.unify(a, x, e.s)?;
            }
            self.shape(v, Domain::Option(a), e.s)?;
        } else {
            let b = self.fresh(e.s);
            self.narrow(b, ITEM, e.s)?;
            let x = self.expr(&args[0])?;
            self.unify(if n == "Ok" { a } else { b }, x, e.s)?;
            self.shape(v, Domain::Result(a, b), e.s)?;
        }
        Ok(v)
    }
    #[inline(never)]
    fn check_call_collections(
        &mut self,
        e: &Expr,
        v: usize,
        _n: &str,
        args: &[Expr],
        op: &str,
    ) -> Res<usize> {
        self.list = true;
        let constructor = match op {
            "list" => Some(Scalar::Int),
            "floats" => Some(Scalar::Float),
            "bools" => Some(Scalar::Bool),
            _ => None,
        };
        if let Some(k) = constructor {
            if args.len() > 1024 {
                return Err(Error::at(
                    "TERN-E0204",
                    e.s,
                    "list initializer supports at most 1024 values",
                ));
            }
            for arg in args {
                let a = self.expr(arg)?;
                self.narrow(a, mask(k.ty()), e.s)?;
            }
            self.shape(v, Domain::List(k), e.s)?;
        } else {
            let arity = match op {
                "live" => 0,
                "clone" | "len" | "pop" | "try_pop" | "clear" => 1,
                "get" | "try_get" | "push" => 2,
                "set" => 3,
                _ => return Err(Error::at("TERN-E0202", e.s, "unknown List function")),
            };
            if args.len() != arity {
                return Err(Error::at("TERN-E0204", e.s, "wrong List argument count"));
            }
            if op == "live" {
                self.narrow(v, INT, e.s)?;
            } else {
                let ExprKind::Name(name) = &args[0].kind else {
                    return Err(Error::at(
                        "TERN-E0211",
                        e.s,
                        "collection operation requires named List owner or loan",
                    ));
                };
                let binding = self.binding(name, e.s)?;
                let first = self.expr(&args[0])?;
                let root = self.root(first);
                let (k, mutable) = match self.m[root] {
                    Domain::List(k) => (k, binding.mutable),
                    Domain::ListLoan(k, m) => (k, m),
                    _ => return Err(Error::at("TERN-E0211", e.s, "expected List owner or loan")),
                };
                if matches!(op, "push" | "set" | "pop" | "try_pop" | "clear") && !mutable {
                    return Err(Error::at(
                        "TERN-E0206",
                        e.s,
                        "collection mutation requires var List or mutable loan",
                    ));
                }
                for (index, arg) in args.iter().enumerate().skip(1) {
                    let arg = self.expr(arg)?;
                    let t = if (op == "set" && index == 2) || op == "push" {
                        mask(k.ty())
                    } else {
                        INT
                    };
                    self.narrow(arg, t, e.s)?;
                }
                match op {
                    "clone" => self.shape(v, Domain::List(k), e.s)?,
                    "len" => self.narrow(v, INT, e.s)?,
                    "get" | "pop" => self.narrow(v, mask(k.ty()), e.s)?,
                    "try_get" | "try_pop" => {
                        let item = self.fresh(e.s);
                        self.narrow(item, mask(k.ty()), e.s)?;
                        self.shape(v, Domain::Option(item), e.s)?;
                    }
                    _ => self.narrow(v, UNIT, e.s)?,
                }
            }
        }
        Ok(v)
    }
    #[inline(never)]
    fn check_call_json(
        &mut self,
        e: &Expr,
        v: usize,
        _n: &str,
        args: &[Expr],
        op: &str,
    ) -> Res<usize> {
        self.text = true;
        self.json_query = true;
        let arity = match op {
            "valid" | "quote" => 1,
            "exists" | "is_null" | "get_int" | "get_float" | "get_bool" | "get_text" | "size" => 2,
            _ => return Err(Error::at("TERN-E0202", e.s, "unknown JSON operation")),
        };
        if args.len() != arity {
            return Err(Error::at("TERN-E0204", e.s, "wrong JSON argument count"));
        }
        if !matches!(args[0].kind, ExprKind::Name(_)) {
            return Err(Error::at(
                "TERN-E0211",
                e.s,
                "JSON requires a named Text owner or loan",
            ));
        }
        let a = self.expr(&args[0])?;
        let root = self.root(a);
        if !matches!(self.m[root], Domain::Text | Domain::TextLoan(_)) {
            return Err(Error::at(
                "TERN-E0211",
                e.s,
                "expected named Text owner or loan",
            ));
        }
        if arity == 2 {
            let path = self.expr(&args[1])?;
            self.narrow(path, STR, e.s)?;
        }
        match op {
            "valid" | "exists" | "is_null" | "get_bool" => self.narrow(v, BOOL, e.s)?,
            "get_int" | "size" => self.narrow(v, INT, e.s)?,
            "get_float" => self.narrow(v, FLOAT, e.s)?,
            "get_text" | "quote" => self.shape(v, Domain::Text, e.s)?,
            _ => unreachable!(),
        }
        Ok(v)
    }
    #[inline(never)]
    fn check_call_io(
        &mut self,
        e: &Expr,
        v: usize,
        _n: &str,
        args: &[Expr],
        op: &str,
    ) -> Res<usize> {
        self.text = true; // optional shared input/Text runtime
        match op {
            "arg_count" if args.is_empty() => {
                self.process_args = true;
                self.narrow(v, INT, e.s)?;
            }
            "arg" if args.len() == 1 => {
                self.process_args = true;
                let index = self.expr(&args[0])?;
                self.narrow(index, INT, e.s)?;
                self.shape(v, Domain::Text, e.s)?;
            }
            "read_stdin" if args.is_empty() => {
                self.stdin_read = true;
                self.shape(v, Domain::Text, e.s)?;
            }
            _ => {
                return Err(Error::at(
                    "TERN-E0204",
                    e.s,
                    "invalid std.io operation or argument count",
                ))
            }
        }
        Ok(v)
    }
    #[inline(never)]
    fn check_call_fs_read(&mut self, e: &Expr, v: usize, _n: &str, args: &[Expr]) -> Res<usize> {
        self.text = true;
        self.fs_read = true;
        if !matches!(args, [Expr { kind: ExprKind::Str(name), .. }] if crate::effects::valid_file_name(name))
        {
            return Err(Error::at(
                "TERN-E0403",
                e.s,
                "fs.read_text requires one literal ASCII basename (1..64)",
            ));
        }
        let arg = self.expr(&args[0])?;
        self.narrow(arg, STR, e.s)?;
        self.shape(v, Domain::Text, e.s)?;
        Ok(v)
    }
    #[inline(never)]
    fn check_call_text(
        &mut self,
        e: &Expr,
        v: usize,
        _n: &str,
        args: &[Expr],
        op: &str,
    ) -> Res<usize> {
        self.text = true;
        let arity = match op {
            "new" | "clone" | "bytes" | "chars" | "print" | "from_int" | "from_bool"
            | "parse_int" | "parse_float" | "parse_bool" | "trim" => 1,
            "append" | "equals" | "contains" | "find" | "concat" | "append_text" => 2,
            "slice" | "replace" => 3,
            "live" => 0,
            _ => return Err(Error::at("TERN-E0202", e.s, "unknown text function")),
        };
        if args.len() != arity {
            return Err(Error::at("TERN-E0204", e.s, "wrong text argument count"));
        }
        if matches!(op, "new" | "from_int" | "from_bool") {
            let a = self.expr(&args[0])?;
            self.narrow(
                a,
                match op {
                    "from_int" => INT,
                    "from_bool" => BOOL,
                    _ => STR,
                },
                e.s,
            )?;
        } else if op != "live" {
            let ExprKind::Name(name) = &args[0].kind else {
                return Err(Error::at(
                    "TERN-E0211",
                    e.s,
                    "text operation requires a named Text owner or loan",
                ));
            };
            let bind = self.binding(name, e.s)?;
            let a = self.expr(&args[0])?;
            let root = self.root(a);
            let mutability = match self.m[root] {
                Domain::Text => bind.mutable,
                Domain::TextLoan(m) => m,
                _ => return Err(Error::at("TERN-E0211", e.s, "expected Text owner or loan")),
            };
            if matches!(op, "append" | "append_text") && !mutability {
                return Err(Error::at(
                    "TERN-E0206",
                    e.s,
                    "append requires var Text or mutable loan",
                ));
            }
            if matches!(op, "concat" | "append_text") {
                if !matches!(args[1].kind, ExprKind::Name(_)) {
                    return Err(Error::at(
                        "TERN-E0211",
                        e.s,
                        "text operation requires a named Text owner or loan",
                    ));
                }
                let second = self.expr(&args[1])?;
                let root = self.root(second);
                if !matches!(self.m[root], Domain::Text | Domain::TextLoan(_)) {
                    return Err(Error::at("TERN-E0211", e.s, "expected Text owner or loan"));
                }
            } else {
                for arg in args.iter().skip(1) {
                    let second = self.expr(arg)?;
                    self.narrow(second, if op == "slice" { INT } else { STR }, e.s)?;
                }
            }
        }
        match op {
            "new" | "clone" | "slice" | "concat" | "replace" | "from_int" | "from_bool"
            | "trim" => self.shape(v, Domain::Text, e.s)?,
            "parse_int" | "parse_float" | "parse_bool" => {
                let item = self.fresh(e.s);
                self.narrow(
                    item,
                    match op {
                        "parse_int" => INT,
                        "parse_float" => FLOAT,
                        _ => BOOL,
                    },
                    e.s,
                )?;
                self.shape(v, Domain::Option(item), e.s)?;
            }
            "bytes" | "chars" | "live" | "find" => self.narrow(v, INT, e.s)?,
            "equals" | "contains" => self.narrow(v, BOOL, e.s)?,
            _ => self.narrow(v, UNIT, e.s)?,
        }
        Ok(v)
    }
    #[inline(never)]
    fn check_call_db_text(&mut self, e: &Expr, v: usize, n: &str, args: &[Expr]) -> Res<usize> {
        self.db = true;
        self.text = true;
        let (arity, integer, borrowed, query) = match n {
            "std.db.bind_text_owned" | "std.db.pg_bind_text_owned" => (2, false, true, false),
            "std.db.bind_int_text" | "std.db.pg_bind_int_text" => (3, true, true, false),
            "std.db.query_text" | "std.db.pg_query_text" => (1, false, false, true),
            "std.db.query_text_int" | "std.db.pg_query_text_int" => (2, true, false, true),
            "std.db.query_text_owned" | "std.db.pg_query_text_owned" => (2, false, true, true),
            _ => unreachable!(),
        };
        if args.len() != arity {
            return Err(Error::at(
                "TERN-E0204",
                e.s,
                "wrong database Text argument count",
            ));
        }
        if n.starts_with("std.db.pg_")
            && !matches!(&args[0].kind,ExprKind::Str(sql) if !sql.is_empty() && sql.len()<=8192 && !sql.contains('\0'))
        {
            return Err(Error::at(
                "TERN-E0240",
                e.s,
                "PostgreSQL Text query or command requires literal SQL 1..8192 bytes",
            ));
        }
        let sql = self.expr(&args[0])?;
        self.narrow(sql, STR, e.s)?;
        if integer {
            let id = self.expr(&args[1])?;
            self.narrow(id, INT, e.s)?;
        }
        if borrowed {
            let arg = &args[arity - 1];
            if !matches!(arg.kind, ExprKind::Name(_)) {
                return Err(Error::at(
                    "TERN-E0211",
                    arg.s,
                    "database Text parameter requires a named Text owner or loan",
                ));
            }
            let value = self.expr(arg)?;
            let root = self.root(value);
            if !matches!(self.m[root], Domain::Text | Domain::TextLoan(_)) {
                return Err(Error::at(
                    "TERN-E0211",
                    arg.s,
                    "expected Text owner or loan",
                ));
            }
        }
        if query {
            self.shape(v, Domain::Text, e.s)?;
        } else {
            self.narrow(v, INT, e.s)?;
        }
        Ok(v)
    }
    #[inline(never)]
    fn check_call_transaction(
        &mut self,
        e: &Expr,
        v: usize,
        _n: &str,
        args: &[Expr],
    ) -> Res<usize> {
        self.db = true;
        if !(1..=3).contains(&args.len()) {
            return Err(Error::at(
                "TERN-E0204",
                e.s,
                "transaction expects up to two Int arguments followed by local callback",
            ));
        }
        for arg in &args[..args.len() - 1] {
            let value = self.expr(arg)?;
            self.narrow(value, INT, arg.s)?;
        }
        let cb = args.last().unwrap();
        let ExprKind::Name(f) = &cb.kind else {
            return Err(Error::at(
                "TERN-E0241",
                cb.s,
                "transaction callback must be local synchronous fn",
            ));
        };
        if self.async_names.contains(f) {
            return Err(Error::at(
                "TERN-E0241",
                cb.s,
                "async transaction callback denied",
            ));
        }
        let sig = self
            .funcs
            .get(f)
            .cloned()
            .ok_or_else(|| Error::at("TERN-E0202", cb.s, "unknown transaction callback"))?;
        if sig.args.len() != args.len() - 1 {
            return Err(Error::at(
                "TERN-E0204",
                cb.s,
                "transaction callback arity does not match integer arguments",
            ));
        }
        for arg in sig.args {
            self.narrow(arg, INT, cb.s)?;
        }
        self.narrow(sig.ret, INT, cb.s)?;
        self.spans[cb.id] = cb.s;
        self.narrow(cb.id, UNIT, cb.s)?;
        self.transactions.push((f.clone(), cb.s));
        self.narrow(v, INT, e.s)?;
        Ok(v)
    }
    #[inline(never)]
    fn check_call_db(
        &mut self,
        e: &Expr,
        v: usize,
        _n: &str,
        args: &[Expr],
        op: &str,
    ) -> Res<usize> {
        self.db = true;
        let ts = match op {
            "exec" | "query" | "open_store" | "pg_open" | "pg_query" | "pg_exec" | "redis_open"
            | "redis_get_int" | "redis_exists" | "maria_open" | "maria_query" | "maria_exec"
            | "mongo_open" | "firestore_open" => {
                vec![STR]
            }
            "mongo_get_int"
            | "mongo_exists"
            | "firestore_try_get_int"
            | "firestore_get_int"
            | "firestore_exists"
            | "firestore_cloud_open"
            | "firestore_cloud_get_int"
            | "firestore_cloud_try_get_int"
            | "firestore_cloud_exists" => vec![STR, STR],
            "mongo_insert_int" | "firestore_insert_int" | "firestore_cloud_insert_int" => {
                vec![STR, STR, INT]
            }
            "mongo_get_bool" | "firestore_get_bool" | "firestore_cloud_get_bool" => {
                vec![STR, STR]
            }
            "mongo_insert_bool"
            | "firestore_insert_bool"
            | "firestore_cloud_insert_bool"
            | "mongo_delete_bool"
            | "firestore_delete_bool"
            | "firestore_cloud_delete_bool" => vec![STR, STR, BOOL],
            "mongo_update_int" | "firestore_update_int" | "firestore_cloud_update_int" => {
                vec![STR, STR, INT, INT]
            }
            "mongo_delete_int" | "firestore_delete_int" | "firestore_cloud_delete_int" => {
                vec![STR, STR, INT]
            }
            "mongo_update_bool" | "firestore_update_bool" | "firestore_cloud_update_bool" => {
                vec![STR, STR, BOOL, BOOL]
            }
            "migrate" => vec![INT, STR],
            "version" => vec![],
            "bind2_int" | "query2_int" => vec![STR, INT, INT],
            "bind_int" | "query_int" | "pg_query_int" | "pg_bind_int" | "redis_set_int"
            | "maria_query_int" | "maria_bind_int" => {
                vec![STR, INT]
            }
            "bind_text" => vec![STR, STR],
            _ => return Err(Error::at("TERN-E0202", e.s, "unknown database function")),
        };
        if args.len() != ts.len() {
            return Err(Error::at(
                "TERN-E0204",
                e.s,
                "wrong database argument count",
            ));
        }
        if (matches!(op, "open_store" | "pg_open" | "maria_open") || op.starts_with("redis_"))
            && !matches!(&args[0].kind,ExprKind::Str(name) if crate::effects::valid_store(name))
        {
            return Err(Error::at(
                "TERN-E0240",
                e.s,
                "database store must be a literal ASCII logical name",
            ));
        }
        if op.starts_with("firestore_cloud_") {
            if args.iter().take(2).any(|a| !matches!(&a.kind, ExprKind::Str(n) if n.len()<=63 && crate::effects::valid_store(n))) {
                            return Err(Error::at("TERN-E0240",e.s,"Firestore cloud requires literal ASCII project, auth mode, collection and key"));
                        }
            if op == "firestore_cloud_open"
                && !matches!((&args[0].kind,&args[1].kind),(ExprKind::Str(n),ExprKind::Str(m)) if crate::effects::valid_cloud_project(n)&&crate::effects::valid_firestore_auth(m))
            {
                return Err(Error::at("TERN-E0240",e.s,"Firestore cloud requires non-demo project and explicit firebase_id or iam_oauth auth mode"));
            }
        } else if op.starts_with("firestore_") {
            let count = if op == "firestore_open" { 1 } else { 2 };
            if args.iter().take(count).any(|a| !matches!(&a.kind, ExprKind::Str(n) if n.len() <= 63 && crate::effects::valid_store(n))) {
                            return Err(Error::at("TERN-E0240", e.s, "Firestore emulator requires literal ASCII project, collection and key names"));
                        }
            if op == "firestore_open"
                && !matches!(&args[0].kind, ExprKind::Str(n) if crate::effects::valid_demo_project(n))
            {
                return Err(Error::at(
                    "TERN-E0240",
                    e.s,
                    "Firestore emulator project must use a demo-* lowercase ID",
                ));
            }
        }
        if op.starts_with("mongo_") {
            let count = if op == "mongo_open" { 1 } else { 2 };
            if args.iter().take(count).any(|a| !matches!(&a.kind, ExprKind::Str(n) if n.len() <= 63 && crate::effects::valid_store(n))) {
                            return Err(Error::at("TERN-E0240", e.s, "MongoDB requires literal ASCII database, collection and key names of up to 63 bytes"));
                        }
        }
        if matches!(
            op,
            "pg_query"
                | "pg_query_int"
                | "pg_exec"
                | "pg_bind_int"
                | "maria_query"
                | "maria_query_int"
                | "maria_exec"
                | "maria_bind_int"
        ) && !matches!(&args[0].kind,ExprKind::Str(sql) if !sql.is_empty()&&sql.len()<=8192&&!sql.contains('\0'))
        {
            return Err(Error::at(
                "TERN-E0240",
                e.s,
                "SQL query or command requires literal SQL 1..8192 bytes",
            ));
        }
        if op == "migrate"
            && !matches!((&args[0].kind,&args[1].kind),(ExprKind::Int(n),ExprKind::Str(sql)) if (1..=10000).contains(n) && !sql.is_empty() && sql.len()<=8192)
        {
            return Err(Error::at(
                "TERN-E0240",
                e.s,
                "migration requires literal version 1..10000 and SQL 1..8192 bytes",
            ));
        }
        for (a, t) in args.iter().zip(ts) {
            let a = self.expr(a)?;
            self.narrow(a, t, e.s)?;
        }
        if matches!(op, "firestore_try_get_int" | "firestore_cloud_try_get_int") {
            self.annotation(
                v,
                Ty::Result(
                    ValueItem::Scalar(Scalar::Int),
                    ValueItem::Scalar(Scalar::Int),
                ),
                e.s,
            )?;
        } else {
            self.narrow(v, if op.ends_with("_get_bool") { BOOL } else { INT }, e.s)?;
        }
        Ok(v)
    }
    #[inline(never)]
    fn check_call_response(&mut self, e: &Expr, v: usize, n: &str, args: &[Expr]) -> Res<usize> {
        let ts = match n {
            "std.http.json_int" => vec![INT, INT],
            "std.http.json_object_int" => vec![INT, STR, INT],
            _ => vec![INT, STR],
        };
        if args.len() != ts.len() {
            return Err(Error::at(
                "TERN-E0204",
                e.s,
                "wrong response constructor arity",
            ));
        }
        for (arg, t) in args.iter().zip(ts) {
            let a = self.expr(arg)?;
            self.narrow(a, t, e.s)?;
        }
        self.shape(v, Domain::Response, e.s)?;
        Ok(v)
    }
    #[inline(never)]
    fn check_call_http_routes(&mut self, e: &Expr, v: usize, n: &str, args: &[Expr]) -> Res<usize> {
        self.http = true;
        if args.len() < 5 || args.len() > 50 || (args.len() - 2) % 3 != 0 {
            return Err(Error::at("TERN-E0204",e.s,"serve_routes expects port, connection limit, and 1..16 (mode,prefix,handler) triplets"));
        }
        for arg in &args[..2] {
            let value = self.expr(arg)?;
            self.narrow(value, INT, e.s)?;
        }
        let port = if let ExprKind::Int(x) = args[0].kind {
            Some(x)
        } else {
            None
        };
        let principal = n.ends_with("_users");
        if principal && port.is_none() {
            return Err(Error::at(
                "TERN-E0230",
                e.s,
                "scoped user routes require a static literal port",
            ));
        }
        let mut seen = std::collections::BTreeSet::new();
        for route in args[2..].chunks_exact(3) {
            let ExprKind::Str(mode) = &route[0].kind else {
                return Err(Error::at(
                    "TERN-E0230",
                    route[0].s,
                    "route mode must be literal",
                ));
            };
            let (post, text) = match mode.as_str() {
                "GET" => (false, false),
                "POST" => (true, false),
                "GET_TEXT" | "GET_PAGE" | "GET_HYDRATE" => (false, true),
                "POST_TEXT" => (true, true),
                _ => {
                    return Err(Error::at(
                        "TERN-E0230",
                        route[0].s,
                        "unsupported route mode",
                    ))
                }
            };
            if mode == "GET_HYDRATE" && (n != "std.http.serve_routes" || port.is_none()) {
                return Err(Error::at(
                    "TERN-E0230",
                    route[0].s,
                    "GET_HYDRATE requires static plaintext loopback serve_routes",
                ));
            }
            let ExprKind::Str(prefix) = &route[1].kind else {
                return Err(Error::at(
                    "TERN-E0230",
                    route[1].s,
                    "route prefix must be literal",
                ));
            };
            if !crate::contracts::valid_prefix(prefix) || !seen.insert((post, prefix.clone())) {
                return Err(Error::at(
                    "TERN-E0230",
                    route[1].s,
                    "invalid or duplicate method/prefix",
                ));
            }
            for arg in &route[..2] {
                let value = self.expr(arg)?;
                self.narrow(value, STR, arg.s)?;
            }
            let ExprKind::Name(f) = &route[2].kind else {
                return Err(Error::at(
                    "TERN-E0230",
                    route[2].s,
                    "expected local JSON handler",
                ));
            };
            if self.async_names.contains(f) {
                return Err(Error::at(
                    "TERN-E0230",
                    route[2].s,
                    "JSON handler must be synchronous",
                ));
            }
            let sig = self
                .funcs
                .get(f)
                .cloned()
                .ok_or_else(|| Error::at("TERN-E0202", route[2].s, "unknown JSON handler"))?;
            let body_index = 1 + usize::from(principal);
            if sig.args.len() != body_index + usize::from(post) {
                return Err(Error::at(
                    "TERN-E0204",
                    route[2].s,
                    "wrong route handler arity",
                ));
            }
            self.narrow(sig.args[0], INT, route[2].s)?;
            if principal {
                self.narrow(sig.args[1], INT, route[2].s)?;
            }
            if text {
                self.text = true;
                self.shape(sig.ret, Domain::Text, route[2].s)?;
                if post {
                    self.shape(sig.args[body_index], Domain::Text, route[2].s)?;
                }
            } else {
                self.narrow(sig.ret, VALUE, route[2].s)?;
            }
            self.spans[route[2].id] = route[2].s;
            self.narrow(route[2].id, UNIT, route[2].s)?;
            self.json_sites.push(crate::contracts::PendingContract {
                expression: route[1].id,
                group: Some(e.id),
                authenticated: n.ends_with("_auth") || principal,
                principal,
                tls: n.contains("_tls"),
                handler: f.clone(),
                prefix: prefix.clone(),
                post,
                text,
                page: mode == "GET_PAGE" || mode == "GET_HYDRATE",
                hydrate: mode == "GET_HYDRATE",
                port,
                span: route[2].s,
            });
        }
        self.narrow(v, INT, e.s)?;
        Ok(v)
    }
    #[inline(never)]
    fn check_call_http_json(&mut self, e: &Expr, v: usize, n: &str, args: &[Expr]) -> Res<usize> {
        self.http = true;
        let post = n.ends_with("_post");
        let text = n.contains("_text");
        if args.len() != 4 {
            return Err(Error::at(
                "TERN-E0204",
                e.s,
                "typed JSON serve expects port, static path prefix, handler, request limit",
            ));
        }
        for (i, t) in [(0, INT), (1, STR), (3, INT)] {
            let a = self.expr(&args[i])?;
            self.narrow(a, t, e.s)?;
        }
        let ExprKind::Str(prefix) = &args[1].kind else {
            return Err(Error::at(
                "TERN-E0230",
                e.s,
                "typed JSON path prefix must be a literal",
            ));
        };
        if !crate::contracts::valid_prefix(prefix) {
            return Err(Error::at(
                "TERN-E0230",
                e.s,
                "invalid typed JSON path prefix",
            ));
        }
        let ExprKind::Name(f) = &args[2].kind else {
            return Err(Error::at("TERN-E0230", e.s, "expected local JSON handler"));
        };
        if self.async_names.contains(f) {
            return Err(Error::at(
                "TERN-E0230",
                e.s,
                "JSON handler must be synchronous",
            ));
        }
        let sig = self
            .funcs
            .get(f)
            .cloned()
            .ok_or_else(|| Error::at("TERN-E0202", e.s, "unknown JSON handler"))?;
        if sig.args.len() != 1 + usize::from(post) {
            return Err(Error::at(
                "TERN-E0204",
                e.s,
                "GET handler takes Int id; POST handler takes Int id and body record",
            ));
        }
        self.narrow(sig.args[0], INT, e.s)?;
        if text {
            self.text = true;
            self.shape(sig.ret, Domain::Text, e.s)?;
            if post {
                self.shape(sig.args[1], Domain::Text, e.s)?;
            }
        } else {
            self.narrow(sig.ret, VALUE, e.s)?;
        }
        self.spans[args[2].id] = args[2].s;
        self.narrow(args[2].id, UNIT, e.s)?;
        self.narrow(v, INT, e.s)?;
        self.json_sites.push(crate::contracts::PendingContract {
            expression: e.id,
            group: None,
            authenticated: false,
            principal: false,
            tls: false,
            handler: f.clone(),
            prefix: prefix.clone(),
            post,
            text,
            page: false,
            hydrate: false,
            port: if let ExprKind::Int(x) = args[0].kind {
                Some(x)
            } else {
                None
            },
            span: e.s,
        });
        Ok(v)
    }
    #[inline(never)]
    fn check_call_http_api(&mut self, e: &Expr, v: usize, _n: &str, args: &[Expr]) -> Res<usize> {
        self.http = true;
        if args.len() != 4 {
            return Err(Error::at(
                "TERN-E0204",
                e.s,
                "serve_api expects port, path prefix, handler, request limit",
            ));
        }
        for (i, t) in [(0, INT), (1, STR), (3, INT)] {
            let a = self.expr(&args[i])?;
            self.narrow(a, t, e.s)?;
        }
        let ExprKind::Name(f) = &args[2].kind else {
            return Err(Error::at(
                "TERN-E0201",
                e.s,
                "API handler must be a local function",
            ));
        };
        let sig = self
            .funcs
            .get(f)
            .cloned()
            .ok_or_else(|| Error::at("TERN-E0202", e.s, "unknown API handler"))?;
        if sig.args.len() != 1 {
            return Err(Error::at(
                "TERN-E0204",
                e.s,
                "API handler must take one Int path id",
            ));
        }
        self.narrow(sig.args[0], INT, e.s)?;
        self.shape(sig.ret, Domain::Response, e.s)?;
        self.spans[args[2].id] = args[2].s;
        self.narrow(args[2].id, UNIT, e.s)?;
        self.narrow(v, INT, e.s)?;
        Ok(v)
    }
    #[inline(never)]
    fn check_call_http_route(&mut self, e: &Expr, v: usize, _n: &str, args: &[Expr]) -> Res<usize> {
        self.http = true;
        if args.len() != 4 {
            return Err(Error::at(
                "TERN-E0204",
                e.s,
                "http.serve_route expects port,path,handler,request limit",
            ));
        }
        for (i, ty) in [(0, INT), (1, STR), (3, INT)] {
            let a = self.expr(&args[i])?;
            self.narrow(a, ty, e.s)?;
        }
        let ExprKind::Name(f) = &args[2].kind else {
            return Err(Error::at(
                "TERN-E0201",
                e.s,
                "route handler must be a local function",
            ));
        };
        let sig = self
            .funcs
            .get(f)
            .cloned()
            .ok_or_else(|| Error::at("TERN-E0202", e.s, "unknown route handler"))?;
        if !sig.args.is_empty() {
            return Err(Error::at(
                "TERN-E0204",
                e.s,
                "route handler must take no arguments",
            ));
        }
        self.narrow(sig.ret, STR, e.s)?;
        self.spans[args[2].id] = args[2].s;
        self.narrow(args[2].id, UNIT, e.s)?;
        self.narrow(v, INT, e.s)?;
        Ok(v)
    }
    #[inline(never)]
    fn check_call_http_legacy(
        &mut self,
        e: &Expr,
        v: usize,
        _n: &str,
        args: &[Expr],
    ) -> Res<usize> {
        self.http = true;
        if args.len() != 3 {
            return Err(Error::at(
                "TERN-E0204",
                e.s,
                "http.serve expects port, text, request limit",
            ));
        }
        for (a, ty) in args.iter().zip([INT, STR, INT]) {
            let a = self.expr(a)?;
            self.narrow(a, ty, e.s)?;
        }
        self.narrow(v, INT, e.s)?;
        Ok(v)
    }
    #[inline(never)]
    fn check_call_client_api(
        &mut self,
        e: &Expr,
        v: usize,
        _n: &str,
        args: &[Expr],
        op: &str,
    ) -> Res<usize> {
        self.api = true;
        if op == "cancel" {
            if !args.is_empty() {
                return Err(Error::at(
                    "TERN-E0204",
                    e.s,
                    "api.cancel takes no arguments",
                ));
            }
            self.narrow(v, INT, e.s)?;
        } else {
            let post = matches!(op, "post" | "post_text");
            let text = matches!(op, "get_text" | "post_text");
            if !post && !matches!(op, "get" | "get_text") {
                return Err(Error::at("TERN-E0202", e.s, "unknown API operation"));
            }
            if args.len() != 3 + usize::from(post) {
                return Err(Error::at(
                    "TERN-E0204",
                    e.s,
                    "api.get(alias,id,callback) or api.post(alias,id,record,callback)",
                ));
            }
            let ExprKind::Str(alias) = &args[0].kind else {
                return Err(Error::at("TERN-E0250", e.s, "API alias must be literal"));
            };
            if !crate::effects::valid_store(alias) {
                return Err(Error::at("TERN-E0250", e.s, "invalid API alias"));
            }
            let a = self.expr(&args[0])?;
            self.narrow(a, STR, e.s)?;
            let id = self.expr(&args[1])?;
            self.narrow(id, INT, e.s)?;
            let body = if post {
                if text && !matches!(args[2].kind, ExprKind::Name(_)) {
                    return Err(Error::at(
                        "TERN-E0211",
                        args[2].s,
                        "Text API requires a named Text owner or loan",
                    ));
                }
                let value = self.expr(&args[2])?;
                if text {
                    let root = self.root(value);
                    if !matches!(self.m[root], Domain::Text | Domain::TextLoan(_)) {
                        return Err(Error::at(
                            "TERN-E0211",
                            args[2].s,
                            "expected Text owner or loan",
                        ));
                    }
                }
                Some(value)
            } else {
                None
            };
            let cb = args.last().unwrap();
            let ExprKind::Name(callback) = &cb.kind else {
                return Err(Error::at(
                    "TERN-E0250",
                    e.s,
                    "completion callback must be local fn",
                ));
            };
            if self.async_names.contains(callback) {
                return Err(Error::at(
                    "TERN-E0250",
                    e.s,
                    "completion callback must be synchronous",
                ));
            }
            let sig = self
                .funcs
                .get(callback)
                .cloned()
                .ok_or_else(|| Error::at("TERN-E0202", e.s, "unknown completion callback"))?;
            if sig.args.len() != 2 {
                return Err(Error::at(
                    "TERN-E0204",
                    e.s,
                    "completion callback takes status:Int and typed response",
                ));
            }
            self.narrow(sig.args[0], INT, e.s)?;
            self.narrow(sig.ret, UNIT, e.s)?;
            if text {
                self.text = true;
                self.shape(sig.args[1], Domain::Text, e.s)?;
            }
            self.spans[cb.id] = cb.s;
            self.narrow(cb.id, UNIT, e.s)?;
            self.api_pending.push(crate::client_api::Pending {
                id: e.id,
                alias: alias.clone(),
                post,
                text,
                body,
                callback: callback.clone(),
                span: e.s,
            });
            self.narrow(v, INT, e.s)?;
        }
        Ok(v)
    }
    #[inline(never)]
    fn check_call_ui(
        &mut self,
        e: &Expr,
        v: usize,
        _n: &str,
        args: &[Expr],
        op: &str,
    ) -> Res<usize> {
        self.ui = true;
        let count = match op {
            "get_int" | "read_state" | "input_int" | "read_text" | "remove" => 1,
            "input" | "input_text" | "on_click_int" => 3,
            "create" => 4,
            _ => 2,
        };
        if args.len() != count {
            return Err(Error::at("TERN-E0204", e.s, "incorrect UI argument count"));
        }
        let a = self.expr(&args[0])?;
        self.narrow(a, STR, e.s)?;
        if op == "on_click" || op == "on_click_int" {
            let typed = op == "on_click_int";
            let callback = if typed { 2 } else { 1 };
            if typed {
                let context = self.expr(&args[1])?;
                self.narrow(context, INT, args[1].s)?;
            }
            let ExprKind::Name(f) = &args[callback].kind else {
                return Err(Error::at(
                    "TERN-E0201",
                    e.s,
                    "expected event handler function",
                ));
            };
            if self.async_names.contains(f) {
                return Err(Error::at(
                    "TERN-E0220",
                    e.s,
                    "async function cannot be a UI callback",
                ));
            }
            let sig = self
                .funcs
                .get(f)
                .cloned()
                .ok_or_else(|| Error::at("TERN-E0202", e.s, "unknown event handler"))?;
            if sig.args.len() != usize::from(typed) {
                return Err(Error::at(
                    "TERN-E0204",
                    e.s,
                    if typed {
                        "event handler must take one Int context"
                    } else {
                        "event handler must take no arguments"
                    },
                ));
            }
            if typed {
                self.narrow(sig.args[0], INT, e.s)?;
            }
            self.narrow(sig.ret, UNIT, e.s)?;
            self.spans[args[callback].id] = args[callback].s;
            self.narrow(args[callback].id, UNIT, e.s)?;
            if typed {
                self.int_events.insert(f.clone());
                if self.int_events.len() > 256 {
                    return Err(Error::at(
                        "TERN-E0260",
                        e.s,
                        "too many contextual UI event handlers",
                    ));
                }
            } else {
                self.events.insert(f.clone());
            }
            self.narrow(v, UNIT, e.s)?;
        } else if op == "remove" {
            self.narrow(v, UNIT, e.s)?;
        } else if ["get_int", "read_state", "input_int"].contains(&op) {
            self.narrow(v, INT, e.s)?;
        } else if op == "read_text" {
            self.text = true;
            self.shape(v, Domain::Text, e.s)?;
        } else if op == "set_classes" {
            if !matches!(&args[0].kind,ExprKind::Str(id) if valid_ui_class_id(id))
                || !matches!(&args[1].kind,ExprKind::Str(classes) if valid_ui_classes(classes))
            {
                return Err(Error::at("TERN-E0240", e.s, "ui.set_classes requires literal element id and up to 32 safe CSS class tokens (512 ASCII bytes)"));
            }
            let b = self.expr(&args[1])?;
            self.narrow(b, STR, e.s)?;
            self.narrow(v, UNIT, e.s)?;
        } else if op == "set_text_owned" {
            self.text = true;
            let arg = &args[1];
            if !matches!(arg.kind, ExprKind::Name(_)) {
                return Err(Error::at(
                    "TERN-E0211",
                    arg.s,
                    "UI text requires named Text owner or loan",
                ));
            }
            let b = self.expr(arg)?;
            let root = self.root(b);
            if !matches!(self.m[root], Domain::Text | Domain::TextLoan(_)) {
                return Err(Error::at(
                    "TERN-E0211",
                    arg.s,
                    "expected Text owner or loan",
                ));
            }
            self.narrow(v, UNIT, e.s)?;
        } else if op == "input_text" {
            for arg in &args[1..] {
                let b = self.expr(arg)?;
                self.narrow(b, STR, e.s)?;
            }
            self.narrow(v, UNIT, e.s)?;
        } else if op == "input" {
            let b = self.expr(&args[1])?;
            self.narrow(b, STR, e.s)?;
            let c = self.expr(&args[2])?;
            self.narrow(c, INT, e.s)?;
            self.narrow(v, UNIT, e.s)?;
        } else if op == "enabled" {
            let b = self.expr(&args[1])?;
            self.narrow(b, BOOL, e.s)?;
            self.narrow(v, UNIT, e.s)?;
        } else if op == "create" {
            for arg in &args[1..] {
                let b = self.expr(arg)?;
                self.narrow(b, STR, e.s)?;
            }
            self.narrow(v, UNIT, e.s)?;
        } else if ["set_int", "set_text", "state_int", "set_state", "bind_int"].contains(&op) {
            let b = self.expr(&args[1])?;
            self.narrow(
                b,
                if ["set_int", "state_int", "set_state"].contains(&op) {
                    INT
                } else {
                    STR
                },
                e.s,
            )?;
            self.narrow(v, UNIT, e.s)?;
        } else {
            return Err(Error::at("TERN-E0202", e.s, "unknown UI function"));
        }
        Ok(v)
    }
    #[inline(never)]
    fn check_call_math(
        &mut self,
        e: &Expr,
        v: usize,
        _n: &str,
        args: &[Expr],
        op: &str,
    ) -> Res<usize> {
        let arity = if ["min", "max"].contains(&op) { 2 } else { 1 };
        if args.len() != arity {
            return Err(Error::at(
                "TERN-E0204",
                e.s,
                "wrong std.math argument count",
            ));
        }
        let a = self.expr(&args[0])?;
        self.narrow(a, INT | FLOAT, e.s)?;
        if arity == 2 {
            let b = self.expr(&args[1])?;
            self.unify(a, b, e.s)?;
        }
        if op == "sqrt" {
            self.narrow(v, FLOAT, e.s)?;
        } else if ["abs", "min", "max"].contains(&op) {
            self.unify(v, a, e.s)?;
        } else {
            return Err(Error::at("TERN-E0202", e.s, "unknown math function"));
        }
        Ok(v)
    }
    #[inline(never)]
    fn check_call_len(&mut self, e: &Expr, v: usize, _n: &str, args: &[Expr]) -> Res<usize> {
        if args.len() != 1 {
            return Err(Error::at(
                "TERN-E0204",
                e.s,
                "len expects one array or List<Int>",
            ));
        }
        let a = self.expr(&args[0])?;
        let root = self.root(a);
        if matches!(self.m[root], Domain::List(_) | Domain::ListLoan(..)) {
            if !matches!(args[0].kind, ExprKind::Name(_)) {
                return Err(Error::at(
                    "TERN-E0211",
                    e.s,
                    "len on List<Int> requires a named owner or loan",
                ));
            }
            self.list = true;
        } else {
            self.array_elem(a, e.s)?;
        }
        self.narrow(v, INT, e.s)?;
        Ok(v)
    }
    #[inline(never)]
    fn check_call_print(&mut self, e: &Expr, v: usize, _n: &str, args: &[Expr]) -> Res<usize> {
        if args.len() != 1 {
            return Err(Error::at("TERN-E0204", e.s, "print expects one argument"));
        }
        let a = self.expr(&args[0])?;
        self.narrow(a, SCALAR, e.s)?;
        if let ExprKind::Str(st) = &args[0].kind {
            for part in interpolation(st, e.s)? {
                if let Part::Name(n) = part {
                    let b = self.binding(&n, e.s)?;
                    self.narrow(b.v, SCALAR, e.s)?;
                }
            }
        }
        self.narrow(v, UNIT, e.s)?;
        Ok(v)
    }
    #[inline(never)]
    fn check_call_user(&mut self, e: &Expr, v: usize, n: &str, args: &[Expr]) -> Res<usize> {
        if self.async_names.contains(n) {
            return Err(Error::at(
                "TERN-E0220",
                e.s,
                "async functions are run through task.run/run_for or task.run_int/run_for_int",
            ));
        }
        let sig = self
            .funcs
            .get(n)
            .cloned()
            .ok_or_else(|| Error::at("TERN-E0202", e.s, format!("unknown function {n}")))?;
        if sig.args.len() != args.len() {
            return Err(Error::at(
                "TERN-E0204",
                e.s,
                format!("{n} expects {} arguments", sig.args.len()),
            ));
        }
        for (a, p) in args.iter().zip(sig.args) {
            self.pre_shape_heap_variant(a, p)?;
            let a = self.expr(a)?;
            self.unify(a, p, e.s)?;
        }
        self.unify(v, sig.ret, e.s)?;
        Ok(v)
    }
    fn pre_shape_heap_variant(&mut self, e: &Expr, expected: usize) -> Res<()> {
        let root = self.root(expected);
        if let d @ (Domain::HeapOption(_) | Domain::HeapResult(..)) = self.m[root] {
            self.shape(e.id, d, e.s)?;
        }
        Ok(())
    }
    fn scoped(&mut self, b: &[Stmt]) -> Res<bool> {
        self.scopes.push(HashMap::new());
        let ret = self.block(b);
        self.scopes.pop();
        ret
    }
    fn block(&mut self, b: &[Stmt]) -> Res<bool> {
        let mut returned = false;
        for st in b {
            if returned {
                return Err(Error::at("TERN-E0205", st.s, "unreachable statement"));
            }
            let s = st.s;
            match &st.kind {
                StmtKind::Let(n, mutable, constant, t, e) => {
                    if *constant && !literal_constant(e) {
                        return Err(Error::at(
                            "TERN-E0208",
                            s,
                            "const currently requires a scalar literal",
                        ));
                    }

                    if let Some(t) = t.filter(|t| t.heap_variant()) {
                        self.annotation(e.id, t, s)?;
                    }
                    let v = self.expr(e)?;
                    self.narrow(v, VALUE, s)?;
                    if let Some(t) = t {
                        self.annotation(v, *t, s)?;
                    }
                    self.bind(n, v, *mutable, s)?;
                }
                StmtKind::Unpack(bindings, e) => {
                    if !matches!(&e.kind,ExprKind::Call(n,_) if n=="move") {
                        return Err(Error::at(
                            "TERN-E0212",
                            s,
                            "own struct unpack requires move(record)",
                        ));
                    }
                    let v = self.expr(e)?;
                    let root = self.root(v);
                    let Domain::OwnerRecord(id) = self.m[root] else {
                        return Err(Error::at("TERN-E0201", s, "unpack requires an own struct"));
                    };
                    let def = self.records[&id].clone();
                    let layout = crate::affine_record::Layout::checked(id, &def.fields)
                        .map_err(|_| Error::at("TERN-E0200", s, "invalid owning record layout"))?;
                    let resolved = layout.unpack(bindings).map_err(|_| {
                        Error::at(
                            "TERN-E0204",
                            s,
                            "unpack requires every field exactly once and unique binding names",
                        )
                    })?;
                    for (f, name) in layout.fields().iter().zip(resolved) {
                        if let Some(name) = name {
                            let slot = self.fresh(s);
                            self.annotation(slot, f.ty, s)?;
                            self.bind(name, slot, false, s)?;
                        }
                    }
                }
                StmtKind::Assign(n, op, e) => {
                    let b = self.binding(n, s)?;
                    if !b.mutable {
                        return Err(Error::at(
                            "TERN-E0206",
                            s,
                            format!("{n} is immutable; use var"),
                        ));
                    }
                    self.pre_shape_heap_variant(e, b.v)?;
                    let v = self.expr(e)?;
                    self.unify(b.v, v, s)?;
                    if op != "=" {
                        self.narrow(v, INT | FLOAT, s)?;
                    }
                }
                StmtKind::SetIndex(n, i, e) => {
                    let b = self.binding(n, s)?;
                    let root = self.root(b.v);
                    let list = match self.m[root] {
                        Domain::List(k) | Domain::ListLoan(k, _) => Some(k),
                        _ => None,
                    };
                    let mutable = match self.m[root] {
                        Domain::ListLoan(_, m) => m,
                        _ => b.mutable,
                    };
                    if !mutable {
                        return Err(Error::at(
                            "TERN-E0206",
                            s,
                            "collection is immutable; use var or mutable loan",
                        ));
                    }
                    let idx = self.expr(i)?;
                    self.narrow(idx, INT, s)?;
                    if let Some(k) = list {
                        self.list = true;
                        let val = self.expr(e)?;
                        self.narrow(val, mask(k.ty()), s)?;
                    } else {
                        let elem = self.array_elem(b.v, s)?;
                        let val = self.expr(e)?;
                        self.unify(elem, val, s)?;
                    }
                }
                StmtKind::SetField(n, f, e) => {
                    let b = self.binding(n, s)?;
                    if !b.mutable {
                        return Err(Error::at("TERN-E0206", s, "struct is immutable; use var"));
                    }
                    let t = self.record_field(b.v, f, s)?;
                    let val = self.expr(e)?;
                    self.annotation(val, t, s)?;
                }
                StmtKind::SetPlace(n, steps, e) => {
                    let b = self.binding(n, s)?;
                    if !b.mutable {
                        return Err(Error::at(
                            "TERN-E0206",
                            s,
                            "aggregate is immutable; use var",
                        ));
                    }
                    let mut v = b.v;
                    for step in steps {
                        match step {
                            PlaceStep::Field(f) => {
                                let t = self.record_field(v, f, s)?;
                                v = self.fresh(s);
                                self.annotation(v, t, s)?;
                            }
                            PlaceStep::Index(i) => {
                                let index = self.expr(i)?;
                                self.narrow(index, INT, s)?;
                                v = self.array_elem(v, s)?;
                            }
                        }
                    }
                    let val = self.expr(e)?;
                    self.unify(v, val, s)?;
                }
                StmtKind::ForEach(n, a, body) => {
                    let a = self.expr(a)?;
                    let elem = self.array_elem(a, s)?;
                    self.scopes.push(HashMap::new());
                    self.bind(n, elem, false, s)?;
                    self.block(body)?;
                    self.scopes.pop();
                }
                StmtKind::Expr(e) => {
                    self.expr(e)?;
                }
                StmtKind::Await(e) => {
                    self.task = true;
                    let ExprKind::Call(n, args) = &e.kind else {
                        return Err(Error::at(
                            "TERN-E0220",
                            e.s,
                            "expected await task.sleep(Int) or task.send(Int,Int)",
                        ));
                    };
                    if !((n == "std.task.sleep" && args.len() == 1)
                        || (n == "std.task.send" && args.len() == 2))
                    {
                        return Err(Error::at(
                            "TERN-E0220",
                            e.s,
                            "expected await task.sleep(Int) or task.send(Int,Int)",
                        ));
                    }
                    self.spans[e.id] = e.s;
                    for arg in args {
                        let a = self.expr(arg)?;
                        self.narrow(a, INT, e.s)?;
                    }
                    self.narrow(e.id, UNIT, e.s)?;
                }
                StmtKind::AwaitRecv(name, mutable, t, e) => {
                    self.task = true;
                    let ExprKind::Call(n, args) = &e.kind else {
                        return Err(Error::at(
                            "TERN-E0220",
                            e.s,
                            "await binding requires task.recv(Int)",
                        ));
                    };
                    let timed_recv = n == "std.task.recv_for";
                    let timed_send = n == "std.task.send_for";
                    let file_int = n == "std.fs.read_int_for";
                    if !((n == "std.task.recv" && args.len() == 1)
                        || (timed_recv && args.len() == 2)
                        || (timed_send && args.len() == 3)
                        || (file_int && args.len() == 2))
                    {
                        return Err(Error::at(
                            "TERN-E0220",
                            e.s,
                            "await binding requires task.recv, task.recv_for, task.send_for or fs.read_int_for",
                        ));
                    }
                    self.spans[e.id] = e.s;
                    if file_int {
                        self.fs_read = true;
                        self.text = true; // native memory/file runtime link unit
                        if !matches!(&args[0].kind, ExprKind::Str(name) if crate::effects::valid_file_name(name))
                        {
                            return Err(Error::at(
                                "TERN-E0403",
                                e.s,
                                "fs.read_int_for requires a literal ASCII basename (1..64)",
                            ));
                        }
                        let file = self.expr(&args[0])?;
                        self.narrow(file, STR, e.s)?;
                        let timeout = self.expr(&args[1])?;
                        self.narrow(timeout, INT, e.s)?;
                    } else {
                        for arg in args {
                            let a = self.expr(arg)?;
                            self.narrow(a, INT, e.s)?;
                        }
                    }
                    if timed_recv || file_int {
                        self.annotation(e.id, Ty::Option(ValueItem::Scalar(Scalar::Int)), e.s)?;
                    } else if timed_send {
                        self.narrow(e.id, BOOL, e.s)?;
                    } else {
                        self.narrow(e.id, INT, e.s)?;
                    }
                    if let Some(t) = t {
                        self.annotation(e.id, *t, s)?;
                    }
                    self.bind(name, e.id, *mutable, s)?;
                }
                StmtKind::Return(e) => {
                    let ret = self.ret.ok_or_else(|| {
                        Error::at("TERN-E0205", s, "return is only allowed inside a function")
                    })?;
                    if let Some(e) = e {
                        self.pre_shape_heap_variant(e, ret)?;
                        let v = self.expr(e)?;
                        self.unify(ret, v, s)?;
                    } else {
                        self.narrow(ret, UNIT, s)?;
                    }
                    returned = true;
                }
                StmtKind::Borrow(owner, alias, mutable, body) => {
                    let b = self.binding(owner, s)?;
                    let root = self.root(b.v);
                    // A heap loan may be reborrowed lexically; the parent is
                    // frozen until the child scope ends. Shared loans never
                    // upgrade to exclusive access. Scalar loans stay unchanged.
                    let (domain, exclusive) = match self.m[root] {
                        Domain::Owned(payload) => (Domain::Loan(payload, *mutable), b.mutable),
                        Domain::Text => (Domain::TextLoan(*mutable), b.mutable),
                        Domain::List(k) => (Domain::ListLoan(k, *mutable), b.mutable),
                        Domain::TextLoan(parent_mut) => (Domain::TextLoan(*mutable), parent_mut),
                        Domain::ListLoan(k, parent_mut) => {
                            (Domain::ListLoan(k, *mutable), parent_mut)
                        }
                        _ => {
                            return Err(Error::at(
                                "TERN-E0211",
                                s,
                                "borrow requires Owned<T>, Text or List<Int>",
                            ))
                        }
                    };
                    if *mutable && !exclusive {
                        return Err(Error::at(
                            "TERN-E0206",
                            s,
                            if matches!(self.m[root], Domain::TextLoan(_) | Domain::ListLoan(..)) {
                                "cannot exclusively reborrow a shared heap loan"
                            } else {
                                "mutable borrow requires var owner"
                            },
                        ));
                    }
                    let loan = self.fresh(s);
                    self.shape(loan, domain, s)?;
                    self.scopes.push(HashMap::new());
                    self.bind(alias, loan, false, s)?;
                    returned = self.block(body)?;
                    self.scopes.pop();
                }
                StmtKind::Match(v, arms) => {
                    let v = self.expr(v)?;
                    // Patterns also constrain the variant family for inferred function signatures.
                    let first = self.fresh(s);
                    self.narrow(first, ITEM, s)?;
                    let second = self.fresh(s);
                    self.narrow(second, ITEM, s)?;
                    let option = arms
                        .iter()
                        .any(|a| a.variant == "Some" || a.variant == "None");
                    let expected = if option {
                        ["Some", "None"]
                    } else {
                        ["Ok", "Err"]
                    };
                    if arms.len() != 2
                        || expected
                            .iter()
                            .any(|n| arms.iter().filter(|a| a.variant == *n).count() != 1)
                    {
                        return Err(Error::at(
                            "TERN-E0210",
                            s,
                            "match must cover each variant exactly once",
                        ));
                    }
                    let root = self.root(v);
                    if let Domain::HeapResult(a, b) = self.m[root] {
                        if option {
                            return Err(Self::mismatch(s));
                        }
                        let mut all = true;
                        for arm in arms {
                            self.scopes.push(HashMap::new());
                            if let Some(n) = arm.binding.as_ref().filter(|n| n.as_str() != "_") {
                                let slot = self.fresh(arm.s);
                                self.annotation(
                                    slot,
                                    if arm.variant == "Ok" { a.ty() } else { b.ty() },
                                    arm.s,
                                )?;
                                self.bind(n, slot, false, arm.s)?;
                            }
                            all &= self.block(&arm.body)?;
                            self.scopes.pop();
                        }
                        returned = all;
                        continue;
                    }
                    if let Domain::HeapOption(payload) = self.m[root] {
                        if !option {
                            return Err(Self::mismatch(s));
                        }
                        let owner = self.fresh(s);
                        self.annotation(owner, payload.ty(), s)?;
                        let mut all = true;
                        for a in arms {
                            self.scopes.push(HashMap::new());
                            if let Some(n) = &a.binding {
                                if a.variant != "Some" {
                                    return Err(Self::mismatch(a.s));
                                }
                                if n != "_" {
                                    self.bind(n, owner, false, a.s)?;
                                }
                            }
                            all &= self.block(&a.body)?;
                            self.scopes.pop();
                        }
                        returned = all;
                        continue;
                    }
                    self.shape(
                        v,
                        if option {
                            Domain::Option(first)
                        } else {
                            Domain::Result(first, second)
                        },
                        s,
                    )?;
                    let mut all = true;
                    for a in arms {
                        self.scopes.push(HashMap::new());
                        if let Some(n) = &a.binding {
                            if n != "_" {
                                self.bind(
                                    n,
                                    if a.variant == "Err" { second } else { first },
                                    false,
                                    a.s,
                                )?;
                            }
                        }
                        all &= self.block(&a.body)?;
                        self.scopes.pop();
                    }
                    returned = all;
                }
                StmtKind::If(c, a, b) => {
                    let v = self.expr(c)?;
                    self.narrow(v, BOOL, s)?;
                    let ra = self.scoped(a)?;
                    let rb = self.scoped(b)?;
                    returned = ra && rb;
                }
                StmtKind::While(c, b) => {
                    let v = self.expr(c)?;
                    self.narrow(v, BOOL, s)?;
                    self.scoped(b)?;
                }
                StmtKind::For(n, a, b, body) => {
                    let a = self.expr(a)?;
                    let b = self.expr(b)?;
                    self.narrow(a, INT, s)?;
                    self.narrow(b, INT, s)?;
                    self.scopes.push(HashMap::new());
                    self.bind(n, a, false, s)?;
                    self.block(body)?;
                    self.scopes.pop();
                }
            }
        }
        Ok(returned)
    }
    fn resolved(&mut self, v: usize) -> Res<Ty> {
        self.resolved_at(v, 0)
    }
    fn resolved_at(&mut self, v: usize, depth: usize) -> Res<Ty> {
        if depth > 12 {
            return Err(Error::at(
                "TERN-E0260",
                self.spans[v],
                "inferred type nesting exceeds 12",
            ));
        }
        let r = self.root(v);
        match self.m[r] {
            Domain::Mask(m) => decode(m).ok_or_else(|| {
                Error::at(
                    "TERN-E0207",
                    self.spans[v],
                    "ambiguous type; add an explicit annotation",
                )
            }),
            Domain::Array(n, e) => {
                let e = self.resolved_at(e, depth + 1)?;
                Ok(Ty::Array(
                    ValueItem::of(e).ok_or_else(|| {
                        Error::at(
                            "TERN-E0260",
                            self.spans[v],
                            "invalid or oversized copyable type shape",
                        )
                    })?,
                    n,
                ))
            }
            Domain::Record(i) => Ok(Ty::Record(i)),
            Domain::OwnerRecord(i) => Ok(Ty::OwnerRecord(i)),
            Domain::Response => Ok(Ty::Response),
            Domain::Text => Ok(Ty::Text),
            Domain::HeapOption(k) => Ok(Ty::HeapOption(k)),
            Domain::HeapResult(a, b) => Ok(Ty::HeapResult(a, b)),
            Domain::TextLoan(m) => Ok(Ty::TextLoan(m)),
            Domain::List(k) => Ok(Ty::List(k)),
            Domain::ListLoan(k, m) => Ok(Ty::ListLoan(k, m)),
            Domain::Owned(e) => {
                let t = self.resolved_at(e, depth + 1)?;
                Ok(Ty::Owned(
                    Scalar::of(t).ok_or_else(|| Self::mismatch(self.spans[v]))?,
                ))
            }
            Domain::Loan(e, m) => {
                let t = self.resolved_at(e, depth + 1)?;
                Ok(Ty::Loan(
                    Scalar::of(t).ok_or_else(|| Self::mismatch(self.spans[v]))?,
                    m,
                ))
            }
            Domain::Option(e) => {
                let t = self.resolved_at(e, depth + 1)?;
                Ok(Ty::Option(ValueItem::of(t).ok_or_else(|| {
                    Error::at(
                        "TERN-E0260",
                        self.spans[v],
                        "invalid or oversized copyable type shape",
                    )
                })?))
            }
            Domain::Result(a, b) => {
                let a = self.resolved_at(a, depth + 1)?;
                let b = self.resolved_at(b, depth + 1)?;
                Ok(Ty::Result(
                    ValueItem::of(a).ok_or_else(|| {
                        Error::at(
                            "TERN-E0260",
                            self.spans[v],
                            "invalid or oversized copyable type shape",
                        )
                    })?,
                    ValueItem::of(b).ok_or_else(|| {
                        Error::at(
                            "TERN-E0260",
                            self.spans[v],
                            "invalid or oversized copyable type shape",
                        )
                    })?,
                ))
            }
        }
    }
}
pub fn analyze(p: &Program) -> Res<Analysis> {
    let mut layouts = crate::layout::Layouts::new(&p.records)?;
    crate::async_check::validate_syntax(p)?;
    let mut c = Checker {
        api: false,
        api_pending: Vec::new(),
        json_sites: Vec::new(),
        transactions: Vec::new(),
        text: false,
        fs_read: false,
        process_args: false,
        stdin_read: false,
        json_query: false,
        list: false,
        task: p.functions.iter().any(|f| f.asynchronous),
        async_names: p
            .functions
            .iter()
            .filter(|f| f.asynchronous)
            .map(|f| f.name.clone())
            .collect(),
        http: false,
        db: false,
        ui: false,
        events: Default::default(),
        int_events: Default::default(),
        p: (0..p.expr_count).collect(),
        m: vec![Domain::Mask(ALL); p.expr_count],
        records: p.records.iter().map(|r| (r.id, r.clone())).collect(),
        spans: vec![Span::default(); p.expr_count],
        funcs: HashMap::new(),
        scopes: vec![],
        ret: None,
    };
    for f in &p.functions {
        if [
            "print", "len", "Some", "None", "Ok", "Err", "own", "move", "read", "write", "assert",
        ]
        .contains(&f.name.as_str())
            || p.records.iter().any(|r| r.name == f.name)
            || c.funcs.contains_key(&f.name)
        {
            return Err(Error::at(
                "TERN-E0203",
                f.s,
                "duplicate or reserved function name",
            ));
        }
        let mut args = Vec::new();
        for (_, t) in &f.params {
            let v = c.fresh(f.s);
            c.narrow(v, VALUE, f.s)?;
            if let Some(t) = t {
                // Only explicit synchronous heap-loan parameters may use loan
                // annotations. All other annotation positions still reject them.
                match t {
                    Ty::TextLoan(m) if !f.asynchronous => c.shape(v, Domain::TextLoan(*m), f.s)?,
                    Ty::ListLoan(k, m) if !f.asynchronous => {
                        c.shape(v, Domain::ListLoan(*k, *m), f.s)?
                    }
                    _ => c.annotation(v, *t, f.s)?,
                }
            }
            args.push(v);
        }
        let ret = c.fresh(f.s);
        if let Some(t) = f.ret {
            c.annotation(ret, t, f.s)?;
        }
        if f.asynchronous {
            c.narrow(ret, UNIT, f.s)?;
        }
        if f.name == "main" {
            if !args.is_empty() || !p.entry.is_empty() {
                return Err(Error::at(
                    "TERN-E0205",
                    f.s,
                    "main must take no arguments and cannot coexist with top-level statements",
                ));
            }
            c.narrow(ret, UNIT, f.s)?;
        }
        c.funcs.insert(f.name.clone(), RawSig { args, ret });
    }
    for f in &p.functions {
        let sig = c.funcs[&f.name].clone();
        c.scopes = vec![HashMap::new()];
        c.ret = Some(sig.ret);
        for ((n, _), v) in f.params.iter().zip(sig.args) {
            c.bind(n, v, false, f.s)?;
        }
        if !c.block(&f.body)? {
            c.narrow(sig.ret, UNIT, f.s)?;
        }
    }
    c.scopes = vec![HashMap::new()];
    c.ret = None;
    c.block(&p.entry)?;
    let mut expr = Vec::new();
    for i in 0..p.expr_count {
        expr.push(c.resolved(i)?);
    }
    let mut funcs = HashMap::new();
    for (n, sig) in c.funcs.clone() {
        let args = sig
            .args
            .iter()
            .map(|v| c.resolved(*v))
            .collect::<Res<Vec<_>>>()?;
        let ret = c.resolved(sig.ret)?;
        funcs.insert(n, Sig { args, ret });
    }
    for (i, t) in expr.iter().enumerate() {
        if t.is_aggregate() {
            layouts.checked(*t, c.spans[i])?;
        }
    }
    for f in &p.functions {
        let sig = &funcs[&f.name];
        for t in sig.args.iter().chain(std::iter::once(&sig.ret)) {
            if t.is_aggregate() {
                layouts.checked(*t, f.s)?;
            }
        }
    }
    let text = c.text
        || expr.iter().any(|t| t.requires_text())
        || funcs
            .values()
            .any(|sig| sig.ret.requires_text() || sig.args.iter().any(|t| t.requires_text()));
    let list = c.list
        || expr.iter().any(|t| t.requires_list())
        || funcs
            .values()
            .any(|sig| sig.ret.requires_list() || sig.args.iter().any(|t| t.requires_list()));
    let contracts = crate::contracts::resolve(p, &funcs, c.json_sites)?;
    let api_sites = crate::client_api::resolve(p, &funcs, &expr, c.api_pending)?;
    if c.api && api_sites.is_empty() {
        return Err(Error::at(
            "TERN-E0250",
            Span::default(),
            "API cancel requires at least one request site",
        ));
    }
    let analysis = Analysis {
        api: c.api,
        api_sites,
        api_metadata: None,
        contracts,
        text: text || list || c.process_args || c.stdin_read,
        fs_read: c.fs_read,
        process_args: c.process_args,
        stdin_read: c.stdin_read,
        json_query: c.json_query,
        list,
        task: c.task,
        expr,
        funcs,
        own_records: p
            .records
            .iter()
            .filter(|r| r.owning)
            .map(|r| {
                (
                    r.id,
                    crate::affine_record::Layout::checked(r.id, &r.fields)
                        .expect("checked record layout"),
                )
            })
            .collect(),
        http: c.http,
        db: c.db,
        ui: c.ui,
        events: c.events.into_iter().collect(),
        int_events: c.int_events.into_iter().collect(),
    };
    if !analysis.contracts.is_empty()
        || !c.transactions.is_empty()
        || analysis.fs_read
        || analysis.process_args
        || analysis.stdin_read
        || analysis.db
    {
        let effects = crate::effects::analyze(p);
        if effects.firestore_cloud()
            && (effects.firestore()
                || effects.pg()
                || effects.maria()
                || effects.redis()
                || effects.mongo()
                || effects.db()
                || (effects.http()
                    && (effects.unauthenticated_listener
                        || effects.firestore_unsafe_handler()
                        || effects.firestore_cloud_write()))
                || effects.task()
                || effects.ui()
                || analysis.text
                || analysis.fs_read
                || analysis.process_args
                || analysis.stdin_read)
        {
            return Err(Error::at("TERN-E0403",Span::default(),"Firestore cloud allows standalone scalar or authenticated loopback read-only HTTP with nonfatal reads; no mixing with emulator or other runtimes"));
        }
        if effects.firestore()
            && (effects.pg()
                || effects.maria()
                || effects.redis()
                || effects.mongo()
                || effects.db()
                || effects.task()
                || effects.ui()
                || analysis.text
                || analysis.fs_read
                || analysis.process_args
                || analysis.stdin_read
                || (effects.http()
                    && (effects.unauthenticated_listener
                        || effects.firestore_unsafe_handler()
                        || effects.firestore_write())))
        {
            return Err(Error::at("TERN-E0403", Span::default(), "Firestore emulator allows only standalone scalar or authenticated loopback read-only HTTP; callbacks must use nonfatal reads"));
        }
        if effects.mongo()
            && (effects.pg()
                || effects.maria()
                || effects.redis()
                || effects.db()
                || effects.http()
                || effects.task()
                || effects.ui()
                || analysis.text
                || analysis.fs_read
                || analysis.process_args
                || analysis.stdin_read)
        {
            return Err(Error::at("TERN-E0403", Span::default(), "MongoDB alpha driver supports standalone native scalar programs only; cannot mix with other runtimes yet"));
        }
        if effects.maria()
            && (effects.pg()
                || effects.redis()
                || effects.db()
                || effects.http()
                || effects.task()
                || effects.ui()
                || analysis.text
                || analysis.fs_read
                || analysis.process_args
                || analysis.stdin_read)
        {
            return Err(Error::at("TERN-E0403",Span::default(),"MariaDB alpha driver supports standalone native scalar programs only; cannot mix with other runtimes yet"));
        }
        if effects.redis()
            && (effects.pg()
                || effects.maria()
                || effects.db()
                || effects.http()
                || effects.task()
                || effects.ui()
                || analysis.text
                || analysis.fs_read
                || analysis.process_args
                || analysis.stdin_read)
        {
            return Err(Error::at("TERN-E0403", Span::default(), "Redis alpha driver supports standalone native scalar programs only; cannot mix with SQL, HTTP, tasks, UI, Text or host IO yet"));
        }
        if effects.pg()
            && (effects.http()
                || effects.task()
                || effects.ui()
                || effects.store()
                || effects.db()
                || effects.maria())
        {
            return Err(Error::at("TERN-E0403", Span::default(), "PostgreSQL alpha driver supports synchronous native programs only; cannot mix with HTTP, tasks, UI or SQLite yet"));
        }
        if effects.http_reads_input() {
            return Err(Error::at(
                "TERN-E0403",
                Span::default(),
                "HTTP handlers cannot access files or process input, including transitively",
            ));
        }
        for (handler, span) in &c.transactions {
            if effects.transaction_forbidden(handler) {
                return Err(Error::at("TERN-E0241",*span,"transaction callback cannot reach networking, UI, tasks, nested transaction, file or process input or store administration"));
            }
        }
        crate::async_check::validate_transaction_cpu(
            p,
            c.transactions.iter().map(|(n, _)| n.clone()).collect(),
        )?;
        for c in analysis.contracts.values() {
            if effects.listens(&c.site.handler) {
                return Err(Error::at("TERN-E0230",c.site.span,"typed JSON handlers cannot start another HTTP listener (including transitively)"));
            }
        }
    }
    crate::ownership::verify(p, &analysis)?;
    crate::affine_option_flow::verify(p, &analysis)?;
    crate::async_check::validate_typed(p, &analysis)?;
    Ok(analysis)
}
/// Narrow, explicit class names only. No raw CSS or selector syntax.
fn valid_ui_class_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && (s.as_bytes()[0].is_ascii_alphabetic() || s.starts_with('_'))
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}
fn valid_ui_classes(s: &str) -> bool {
    if s.is_empty() {
        return true;
    }
    if s.len() > 512 {
        return false;
    }
    let mut seen = std::collections::BTreeSet::new();
    for x in s.split(' ') {
        if x.is_empty()
            || x.len() > 64
            || !x.as_bytes()[0].is_ascii_alphanumeric()
                && !x.starts_with('_')
                && !x.starts_with('-')
            || !x.bytes().all(|b| {
                b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':' | b'/' | b'%')
            })
            || !seen.insert(x)
            || seen.len() > 32
        {
            return false;
        }
    }
    true
}
pub enum Part {
    Text(String),
    Name(String),
}
pub fn interpolation(st: &str, s: Span) -> Res<Vec<Part>> {
    let mut out = Vec::new();
    let mut text = String::new();
    let mut chars = st.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                text.push('{');
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
                text.push('}');
            }
            '{' => {
                if !text.is_empty() {
                    out.push(Part::Text(std::mem::take(&mut text)));
                }
                let mut n = String::new();
                let mut found = false;
                for c in chars.by_ref() {
                    if c == '}' {
                        found = true;
                        break;
                    }
                    n.push(c);
                }
                if !found
                    || n.is_empty()
                    || !n
                        .chars()
                        .next()
                        .is_some_and(|x| x == '_' || x.is_alphabetic())
                    || !n.chars().all(|x| x == '_' || x.is_alphanumeric())
                {
                    return Err(Error::at("TERN-E0102",s,"interpolation needs a single identifier; escape literal braces with {{ or }}"));
                }
                out.push(Part::Name(n));
            }
            '}' => return Err(Error::at("TERN-E0102", s, "unescaped closing brace")),
            c => text.push(c),
        }
    }
    if !text.is_empty() {
        out.push(Part::Text(text));
    }
    Ok(out)
}

fn literal_constant(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) | ExprKind::Str(_) => true,
        ExprKind::Unary(_, a) => literal_constant(a),
        _ => false,
    }
}
