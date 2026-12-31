//! Forward affine-resource analysis over typed AST. Text handles are lexical owners.
use crate::{semantic::Analysis, syntax::*, Error, Res};
use std::collections::{BTreeMap, BTreeSet};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Live,
    Moved,
    Frozen,
    Loan,
}
type Env = BTreeMap<String, State>;
fn err(s: Span, msg: impl Into<String>) -> Error {
    Error::at("TERN-E0212", s, msg)
}
struct Flow<'a> {
    a: &'a Analysis,
}
impl Flow<'_> {
    fn state(&self, env: &Env, n: &str, s: Span) -> Res<State> {
        env.get(n)
            .copied()
            .ok_or_else(|| err(s, format!("unknown ownership state for {n}")))
    }
    fn live(&self, env: &Env, n: &str, s: Span) -> Res<State> {
        let state = self.state(env, n, s)?;
        if matches!(state, State::Moved | State::Frozen) {
            return Err(err(s, format!("{n} is moved or currently borrowed")));
        }
        Ok(state)
    }
    fn expr(&self, e: &Expr, env: &mut Env) -> Res<()> {
        if self.a.expr[e.id].heap_resource() {
            return Err(err(
                e.s,
                "Heap owners must be consumed by an owning binding, argument or return; loans cannot escape",
            ));
        }
        self.initializer(e, env)
    }
    fn initializer(&self, e: &Expr, env: &mut Env) -> Res<()> {
        match &e.kind {
            ExprKind::Name(n)
                if matches!(
                    self.a.expr[e.id],
                    Ty::Owned(..)
                        | Ty::Loan(..)
                        | Ty::Text
                        | Ty::HeapOption(_)
                        | Ty::HeapResult(..)
                        | Ty::OwnerRecord(_)
                        | Ty::TextLoan(..)
                        | Ty::List(_)
                        | Ty::ListLoan(..)
                ) =>
            {
                return Err(err(
                    e.s,
                    format!("{n} is affine or borrowed; use move/read/write, not a value copy"),
                ));
            }
            ExprKind::Record(_, fields) if matches!(self.a.expr[e.id], Ty::OwnerRecord(_)) => {
                for (_, field) in fields {
                    if self.a.expr[field.id].heap_owner() {
                        self.initializer(field, env)?;
                    } else {
                        self.expr(field, env)?;
                    }
                }
            }
            ExprKind::Call(n, args)
                if n == "Some" && matches!(self.a.expr[e.id], Ty::HeapOption(_)) =>
            {
                self.initializer(&args[0], env)?;
            }
            ExprKind::Call(n, args)
                if matches!(n.as_str(), "Ok" | "Err")
                    && matches!(self.a.expr[e.id], Ty::HeapResult(..)) =>
            {
                if self.a.expr[args[0].id].heap_owner() {
                    self.initializer(&args[0], env)?;
                } else {
                    self.expr(&args[0], env)?;
                }
            }
            ExprKind::Call(n, args) if ["move", "read", "write"].contains(&n.as_str()) => {
                let ExprKind::Name(cell) = &args[0].kind else {
                    return Err(err(e.s, "expected named owner or loan"));
                };
                let state = self.live(env, cell, e.s)?;
                if n == "move" {
                    if state != State::Live {
                        return Err(err(e.s, "cannot move a loan"));
                    }
                    env.insert(cell.clone(), State::Moved);
                } else if n == "write" {
                    self.expr(&args[1], env)?;
                    self.live(env, cell, e.s)?;
                }
            }
            ExprKind::Call(n, args)
                if (n.starts_with("std.collections.")
                    && ![
                        "std.collections.list",
                        "std.collections.floats",
                        "std.collections.bools",
                        "std.collections.live",
                    ]
                    .contains(&n.as_str()))
                    || (n == "len"
                        && args.first().is_some_and(|arg| {
                            matches!(self.a.expr[arg.id], Ty::List(_) | Ty::ListLoan(..))
                        })) =>
            {
                let ExprKind::Name(owner) = &args[0].kind else {
                    return Err(err(e.s, "expected named List owner or loan"));
                };
                self.live(env, owner, e.s)?;
                for arg in args.iter().skip(1) {
                    self.expr(arg, env)?;
                }
                self.live(env, owner, e.s)?;
            }
            ExprKind::Call(n, args)
                if n.starts_with("std.json.")
                    || (n.starts_with("std.text.")
                        && ![
                            "std.text.new",
                            "std.text.live",
                            "std.text.from_int",
                            "std.text.from_bool",
                        ]
                        .contains(&n.as_str())) =>
            {
                let ExprKind::Name(owner) = &args[0].kind else {
                    return Err(err(e.s, "expected Text binding"));
                };
                self.live(env, owner, e.s)?;
                for a in args.iter().skip(1) {
                    if matches!(self.a.expr[a.id], Ty::Text | Ty::TextLoan(_)) {
                        let ExprKind::Name(name) = &a.kind else {
                            return Err(err(a.s, "expected named Text binding"));
                        };
                        self.live(env, name, a.s)?;
                    } else {
                        self.expr(a, env)?;
                    }
                }
                // Evaluating a later scalar argument may consume the first owner.
                // Reject that program rather than using a stale loaded handle.
                self.live(env, owner, e.s)?;
            }
            ExprKind::Call(n, args)
                if [
                    "std.db.bind_text_owned",
                    "std.db.bind_int_text",
                    "std.db.query_text_owned",
                    "std.db.pg_bind_text_owned",
                    "std.db.pg_bind_int_text",
                    "std.db.pg_query_text_owned",
                    "std.ui.set_text_owned",
                ]
                .contains(&n.as_str()) =>
            {
                // Parameters are evaluated left-to-right; the Text argument is
                // a non-consuming final operand. Scalar arguments may move an
                // owner, so validate the final operand only after those calls.
                for arg in &args[..args.len() - 1] {
                    self.expr(arg, env)?;
                }
                let last = args.last().unwrap();
                let ExprKind::Name(owner) = &last.kind else {
                    return Err(err(last.s, "expected named Text binding"));
                };
                self.live(env, owner, last.s)?;
            }
            ExprKind::Call(n, args) if n == "std.api.post_text" => {
                self.expr(&args[0], env)?;
                self.expr(&args[1], env)?;
                let ExprKind::Name(owner) = &args[2].kind else {
                    return Err(err(args[2].s, "expected named Text binding"));
                };
                self.live(env, owner, args[2].s)?;
            }
            ExprKind::Call(n, args) => {
                // Only existing named heap loans may cross an explicitly typed
                // synchronous call. The same exclusive loan cannot occupy two
                // parameters (even when forwarded by another helper).
                let mut exclusive = BTreeSet::new();
                // UI on_click includes a local function reference, not a runtime value.
                for (i, arg) in args.iter().enumerate() {
                    if crate::async_check::group_shape(n)
                        .is_some_and(|(begin, stride)| i >= begin && (i - begin) % stride == 0)
                    {
                        continue;
                    }
                    if !((n == "std.db.transaction" && i + 1 == args.len())
                        || (n == "std.ui.on_click" && i == 1)
                        || (matches!(n.as_str(), "std.api.get" | "std.api.get_text") && i == 2)
                        || (n == "std.api.post" && i == 3)
                        || (matches!(
                            n.as_str(),
                            "std.http.serve_routes"
                                | "std.http.serve_routes_auth"
                                | "std.http.serve_routes_tls"
                                | "std.http.serve_routes_tls_auth"
                                | "std.http.serve_routes_tls_users"
                        ) && i >= 4
                            && (i - 4) % 3 == 0)
                        || ([
                            "std.http.serve_route",
                            "std.http.serve_api",
                            "std.http.serve_json",
                            "std.http.serve_json_post",
                            "std.http.serve_json_text",
                            "std.http.serve_json_text_post",
                        ]
                        .contains(&n.as_str())
                            && i == 2))
                    {
                        match self.a.funcs.get(n).and_then(|sig| sig.args.get(i)).copied() {
                            Some(t) if t.heap_loan() => {
                                let ExprKind::Name(alias) = &arg.kind else {
                                    return Err(err(
                                        arg.s,
                                        "borrowed parameter requires a named lexical loan",
                                    ));
                                };
                                if self.a.expr[arg.id] != t
                                    || self.live(env, alias, arg.s)? != State::Loan
                                {
                                    return Err(err(
                                        arg.s,
                                        "borrowed parameter requires a live loan of exact type",
                                    ));
                                }
                                if matches!(t, Ty::TextLoan(true) | Ty::ListLoan(_, true))
                                    && !exclusive.insert(alias.as_str())
                                {
                                    return Err(err(
                                        arg.s,
                                        "the same exclusive loan cannot be passed twice",
                                    ));
                                }
                            }
                            Some(t) if t.heap_owner() => self.initializer(arg, env)?,
                            _ => self.expr(arg, env)?,
                        }
                    }
                }
            }
            ExprKind::Binary(op, a, b) if op == "&&" || op == "||" => {
                self.expr(a, env)?;
                let before = env.clone();
                let mut rhs = before.clone();
                self.expr(b, &mut rhs)?;
                *env = Self::merge(&before, &rhs);
            }
            ExprKind::Index(a, b)
                if matches!(self.a.expr[a.id], Ty::List(_) | Ty::ListLoan(..)) =>
            {
                let ExprKind::Name(owner) = &a.kind else {
                    return Err(err(a.s, "list indexing requires a named owner or loan"));
                };
                self.live(env, owner, a.s)?;
                self.expr(b, env)?;
                self.live(env, owner, e.s)?;
            }
            ExprKind::Binary(_, a, b) | ExprKind::Index(a, b) => {
                self.expr(a, env)?;
                self.expr(b, env)?;
            }
            ExprKind::Unary(_, a) | ExprKind::Field(a, _) => self.expr(a, env)?,
            ExprKind::Array(v) => {
                for a in v {
                    self.expr(a, env)?;
                }
            }
            ExprKind::Record(_, v) => {
                for (_, a) in v {
                    self.expr(a, env)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    fn merge(a: &Env, b: &Env) -> Env {
        a.iter()
            .map(|(n, v)| {
                let v2 = b[n];
                (n.clone(), if *v == v2 { *v } else { State::Moved })
            })
            .collect()
    }
    fn scoped(&self, b: &[Stmt], env: &mut Env) -> Res<bool> {
        let outer = env
            .keys()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>();
        let end = self.stmts(b, env)?;
        env.retain(|n, _| outer.contains(n));
        Ok(end)
    }
    fn repeat(&self, body: &[Stmt], env: &mut Env, s: Span) -> Res<()> {
        let before = env.clone();
        let mut after = before.clone();
        let returns = self.scoped(body, &mut after)?;
        if !returns && before != after {
            return Err(err(
                s,
                "loop must preserve outer ownership availability on every repeating path",
            ));
        }
        Ok(())
    }
    fn stmts(&self, stmts: &[Stmt], env: &mut Env) -> Res<bool> {
        for st in stmts {
            let s = st.s;
            match &st.kind {
                StmtKind::Let(n, _, _, _, e) => {
                    self.initializer(e, env)?;
                    if self.a.expr[e.id].heap_loan() {
                        return Err(err(s, "heap loan cannot escape"));
                    }
                    if matches!(self.a.expr[e.id], Ty::Owned(..)) || self.a.expr[e.id].heap_owner()
                    {
                        env.insert(n.clone(), State::Live);
                    }
                }
                StmtKind::Unpack(bindings, e) => {
                    self.initializer(e, env)?;
                    let Ty::OwnerRecord(id) = self.a.expr[e.id] else {
                        unreachable!()
                    };
                    let layout = &self.a.own_records[&id];
                    let resolved = layout.unpack(bindings).expect("validated unpack");
                    for (f, n) in layout.fields().iter().zip(resolved) {
                        if f.ty.heap_owner() {
                            if let Some(n) = n {
                                env.insert(n.into(), State::Live);
                            }
                        }
                    }
                }
                StmtKind::Assign(n, _, e) => {
                    // A moved var may be reinitialized, but never a live borrow/frozen owner.
                    if env.get(n) == Some(&State::Frozen) || env.get(n) == Some(&State::Loan) {
                        return Err(err(s, "cannot assign a frozen owner or lexical loan"));
                    }
                    self.initializer(e, env)?;
                    if env.contains_key(n) {
                        env.insert(n.clone(), State::Live);
                    }
                }
                StmtKind::SetIndex(n, i, e) => {
                    // Only a List can be an affine indexed place after type checking.
                    let affine = env.contains_key(n);
                    if affine {
                        self.live(env, n, s)?;
                    }
                    self.expr(i, env)?;
                    if affine {
                        self.live(env, n, s)?;
                    }
                    self.expr(e, env)?;
                    if affine {
                        self.live(env, n, s)?;
                    }
                }
                StmtKind::SetPlace(_, steps, e) => {
                    for step in steps {
                        if let PlaceStep::Index(i) = step {
                            self.expr(i, env)?
                        }
                    }
                    self.expr(e, env)?;
                }
                StmtKind::SetField(_, _, e) | StmtKind::Expr(e) => self.expr(e, env)?,
                StmtKind::Await(e) | StmtKind::AwaitRecv(_, _, _, e) => self.expr(e, env)?,
                StmtKind::Return(e) => {
                    if let Some(e) = e {
                        if self.a.expr[e.id].heap_owner() {
                            self.initializer(e, env)?;
                        } else {
                            self.expr(e, env)?;
                        }
                    }
                    return Ok(true);
                }
                StmtKind::Borrow(owner, alias, _, body) => {
                    let prior = self.live(env, owner, s)?;
                    if !matches!(prior, State::Live | State::Loan) {
                        return Err(err(s, "borrow requires live owner"));
                    }
                    env.insert(owner.clone(), State::Frozen);
                    env.insert(alias.clone(), State::Loan);
                    let ret = self.scoped(body, env)?;
                    env.remove(alias);
                    // Restore a reborrowed parent to Loan, never Live: it is
                    // still not an owner and cannot be moved or dropped.
                    env.insert(owner.clone(), prior);
                    if ret {
                        return Ok(true);
                    }
                }
                StmtKind::If(e, a, b) => {
                    self.expr(e, env)?;
                    let mut ea = env.clone();
                    let mut eb = env.clone();
                    let ra = self.scoped(a, &mut ea)?;
                    let rb = self.scoped(b, &mut eb)?;
                    match (ra, rb) {
                        (true, true) => return Ok(true),
                        (true, false) => *env = eb,
                        (false, true) => *env = ea,
                        _ => *env = Self::merge(&ea, &eb),
                    }
                }
                StmtKind::Match(e, arms) => {
                    let variant = self.a.expr[e.id];
                    let heap = variant.heap_variant();
                    if heap {
                        if !matches!(&e.kind, ExprKind::Call(n, _) if n == "move") {
                            return Err(err(
                                e.s,
                                if matches!(variant, Ty::HeapResult(..)) {
                                    "owning Result match requires match move(result)"
                                } else {
                                    "owning Option match requires match move(option)"
                                },
                            ));
                        }
                        self.initializer(e, env)?;
                    } else {
                        self.expr(e, env)?;
                    }
                    let mut states = Vec::new();
                    for arm in arms {
                        let mut branch = env.clone();
                        let owner_arm = match variant {
                            Ty::HeapOption(_) => arm.variant == "Some",
                            Ty::HeapResult(a, b) => {
                                if arm.variant == "Ok" {
                                    a.owner().is_some()
                                } else {
                                    b.owner().is_some()
                                }
                            }
                            _ => false,
                        };
                        let binding = if owner_arm {
                            arm.binding.as_ref().filter(|n| n.as_str() != "_")
                        } else {
                            None
                        };
                        if let Some(n) = binding {
                            branch.insert(n.clone(), State::Live);
                        }
                        if !self.scoped(&arm.body, &mut branch)? {
                            if let Some(n) = binding {
                                branch.remove(n);
                            }
                            states.push(branch);
                        }
                    }
                    if states.is_empty() {
                        return Ok(true);
                    }
                    let mut state = states.remove(0);
                    for b in states {
                        state = Self::merge(&state, &b);
                    }
                    *env = state;
                }
                StmtKind::While(e, b) => {
                    let before = env.clone();
                    self.expr(e, env)?;
                    if &before != env {
                        return Err(err(s, "while condition cannot consume an outer owner"));
                    }
                    self.repeat(b, env, s)?;
                }
                StmtKind::For(_, a, b, body) => {
                    self.expr(a, env)?;
                    self.expr(b, env)?;
                    self.repeat(body, env, s)?;
                }
                StmtKind::ForEach(_, a, body) => {
                    self.expr(a, env)?;
                    self.repeat(body, env, s)?;
                }
            }
        }
        Ok(false)
    }
}
pub fn verify(p: &Program, a: &Analysis) -> Res<()> {
    let flow = Flow { a };
    for f in &p.functions {
        let sig = &a.funcs[&f.name];
        if matches!(sig.ret, Ty::Loan(..) | Ty::TextLoan(..) | Ty::ListLoan(..)) {
            return Err(err(f.s, "loans cannot escape through function return"));
        }
        if (sig.ret.heap_variant() || matches!(sig.ret, Ty::OwnerRecord(_)))
            && f.ret != Some(sig.ret)
        {
            return Err(err(
                f.s,
                if matches!(sig.ret, Ty::OwnerRecord(_)) {
                    "own struct return needs an explicit annotation"
                } else if matches!(sig.ret, Ty::HeapResult(..)) {
                    "owning Result return needs an explicit annotation"
                } else {
                    "owning Option return needs an explicit annotation"
                },
            ));
        }
        let mut env = Env::new();
        for ((n, annotation), t) in f.params.iter().zip(&sig.args) {
            if t.heap_loan() {
                if f.asynchronous || *annotation != Some(*t) {
                    return Err(err(
                        f.s,
                        "heap loans require an explicit synchronous borrowed parameter",
                    ));
                }
                env.insert(n.clone(), State::Loan);
            } else if matches!(t, Ty::Loan(..)) {
                return Err(err(f.s, "scalar loans cannot cross function boundaries"));
            } else if matches!(t, Ty::Owned(..)) || t.heap_owner() {
                if (t.heap_variant() || matches!(t, Ty::OwnerRecord(_)))
                    && (f.asynchronous || *annotation != Some(*t))
                {
                    return Err(err(
                        f.s,
                        if matches!(t, Ty::OwnerRecord(_)) {
                            "own struct parameter needs explicit synchronous annotation"
                        } else if matches!(t, Ty::HeapResult(..)) {
                            "owning Result parameter needs explicit synchronous annotation"
                        } else {
                            "owning Option parameter needs explicit synchronous annotation"
                        },
                    ));
                }
                env.insert(n.clone(), State::Live);
            }
        }
        flow.stmts(&f.body, &mut env)?;
    }
    flow.stmts(&p.entry, &mut Env::new())?;
    Ok(())
}
