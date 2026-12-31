//! Conservative, nonmutating style diagnostics on the verified program.
use crate::{semantic::interpolation, syntax::*};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
#[derive(Debug, Clone)]
pub struct Warning {
    pub code: &'static str,
    pub span: Span,
    pub message: String,
}
#[derive(Default)]
struct Scan {
    calls: BTreeSet<String>,
    names: BTreeSet<String>,
    mutations: BTreeSet<String>,
    vars: BTreeMap<String, Vec<Span>>,
}
impl Scan {
    fn expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Name(n) => {
                self.names.insert(n.clone());
            }
            ExprKind::Call(n, args) => {
                self.calls.insert(n.clone());
                if matches!(
                    n.as_str(),
                    "write"
                        | "std.text.append"
                        | "std.text.append_text"
                        | "std.collections.push"
                        | "std.collections.set"
                        | "std.collections.pop"
                        | "std.collections.try_pop"
                        | "std.collections.clear"
                ) {
                    if let Some(Expr {
                        kind: ExprKind::Name(x),
                        ..
                    }) = args.first()
                    {
                        self.mutations.insert(x.clone());
                    }
                }
                if n == "print" {
                    if let Some(Expr {
                        kind: ExprKind::Str(s),
                        ..
                    }) = args.first()
                    {
                        if let Ok(parts) = interpolation(s, e.s) {
                            for p in parts {
                                if let crate::semantic::Part::Name(n) = p {
                                    self.names.insert(n);
                                }
                            }
                        }
                    }
                }
                for a in args {
                    self.expr(a);
                }
            }
            ExprKind::Unary(_, a) | ExprKind::Field(a, _) => self.expr(a),
            ExprKind::Binary(_, a, b) | ExprKind::Index(a, b) => {
                self.expr(a);
                self.expr(b);
            }
            ExprKind::Array(v) => {
                for a in v {
                    self.expr(a);
                }
            }
            ExprKind::Record(_, v) => {
                for (_, a) in v {
                    self.expr(a);
                }
            }
            _ => {}
        }
    }
    fn stmts(&mut self, b: &[Stmt]) {
        for s in b {
            match &s.kind {
                StmtKind::Let(n, m, _, _, e) | StmtKind::AwaitRecv(n, m, _, e) => {
                    if *m {
                        self.vars.entry(n.clone()).or_default().push(s.s);
                    }
                    self.expr(e);
                }
                StmtKind::Assign(n, _, e) | StmtKind::SetField(n, _, e) => {
                    self.mutations.insert(n.clone());
                    self.expr(e);
                }
                StmtKind::SetPlace(n, steps, e) => {
                    self.mutations.insert(n.clone());
                    for step in steps {
                        if let PlaceStep::Index(i) = step {
                            self.expr(i)
                        }
                    }
                    self.expr(e);
                }
                StmtKind::SetIndex(n, a, b) => {
                    self.mutations.insert(n.clone());
                    self.expr(a);
                    self.expr(b);
                }
                StmtKind::Unpack(_, e) | StmtKind::Expr(e) | StmtKind::Await(e) => self.expr(e),
                StmtKind::Return(e) => {
                    if let Some(e) = e {
                        self.expr(e);
                    }
                }
                StmtKind::If(e, a, b) => {
                    self.expr(e);
                    self.stmts(a);
                    self.stmts(b);
                }
                StmtKind::Match(e, arms) => {
                    self.expr(e);
                    for a in arms {
                        self.stmts(&a.body);
                    }
                }
                StmtKind::Borrow(n, _, m, b) => {
                    if *m {
                        self.mutations.insert(n.clone());
                    }
                    self.stmts(b);
                }
                StmtKind::While(e, b) | StmtKind::ForEach(_, e, b) => {
                    self.expr(e);
                    self.stmts(b);
                }
                StmtKind::For(_, a, b, c) => {
                    self.expr(a);
                    self.expr(b);
                    self.stmts(c);
                }
            }
        }
    }
    fn var_warnings(&self, out: &mut Vec<Warning>) {
        for (n, spans) in &self.vars {
            if spans.len() == 1 && !self.mutations.contains(n) {
                out.push(Warning {
                    code: "TERN-W0002",
                    span: spans[0],
                    message: format!("var {n} is never mutated; use let if intentional"),
                });
            }
        }
    }
}
pub fn analyze(p: &Program) -> Vec<Warning> {
    let mut warnings = Vec::new();
    let mut entry = Scan::default();
    entry.stmts(&p.entry);
    entry.var_warnings(&mut warnings);
    let mut scans = BTreeMap::new();
    for f in &p.functions {
        let mut s = Scan::default();
        s.stmts(&f.body);
        if f.s.source == 0 {
            s.var_warnings(&mut warnings);
        }
        scans.insert(f.name.clone(), s);
    }
    let mut queue: VecDeque<_> = entry.calls.iter().chain(&entry.names).cloned().collect();
    for f in &p.functions {
        if f.public || f.name == "main" {
            queue.push_back(f.name.clone());
        }
    }
    let mut visited = BTreeSet::new();
    while let Some(n) = queue.pop_front() {
        if !visited.insert(n.clone()) {
            continue;
        }
        if let Some(s) = scans.get(&n) {
            for c in s.calls.iter().chain(&s.names) {
                queue.push_back(c.clone());
            }
        }
    }
    for f in &p.functions {
        if f.s.source == 0 && !f.public && !visited.contains(&f.name) {
            warnings.push(Warning {
                code: "TERN-W0001",
                span: f.s,
                message: format!(
                    "private function {} is not reachable from main or exported functions",
                    f.name
                ),
            });
        }
    }
    let mut local_calls = entry.calls;
    for f in &p.functions {
        if f.s.source == 0 {
            local_calls.extend(scans[&f.name].calls.iter().cloned());
        }
    }
    for i in &p.imports {
        if !local_calls.iter().any(|n| {
            n.starts_with(&format!("{}::", i.path)) || n.starts_with(&format!("{}.", i.path))
        }) {
            warnings.push(Warning {
                code: "TERN-W0003",
                span: i.s,
                message: format!("import {} appears unused", i.alias),
            });
        }
    }
    warnings.sort_by_key(|w| (w.span.source, w.span.offset, w.code));
    warnings
}
