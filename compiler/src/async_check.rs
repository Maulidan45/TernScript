//! Bounded structured timer tasks. Explicit awaits and cooperative loop
//! backedges use compiler-planned, bounded copyable frame slots; no synchronous stack crosses suspension.
use crate::{effects, layout::Layouts, semantic::Analysis, syntax::*, Error, Res};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
fn err(s: Span, msg: impl Into<String>) -> Error {
    Error::at("TERN-E0220", s, msg)
}
fn walk(b: &[Stmt], in_async: bool, allowed: bool) -> Res<()> {
    for st in b {
        match &st.kind {
            StmtKind::Await(_) | StmtKind::AwaitRecv(..) if !allowed => {
                return Err(err(
                    st.s,
                    "await is only allowed in resumable async lexical scopes",
                ))
            }
            StmtKind::If(_, a, b) => {
                walk(a, in_async, allowed)?;
                walk(b, in_async, allowed)?;
            }
            StmtKind::Match(_, arms) => {
                for a in arms {
                    walk(&a.body, in_async, allowed)?;
                }
            }
            StmtKind::While(_, b) | StmtKind::For(_, _, _, b) => {
                if in_async && !allowed {
                    return Err(err(
                        st.s,
                        "cooperative loop cannot suspend inside a non-resumable async scope",
                    ));
                }
                walk(b, in_async, allowed)?;
            }
            StmtKind::Borrow(_, _, _, b) | StmtKind::ForEach(_, _, b) => walk(b, in_async, false)?,
            _ => {}
        }
    }
    Ok(())
}
/// (deadline argument count, descriptor argument count).
/// Central definition shared by rewriting, typing, ownership and lowering.
pub fn group_shape(name: &str) -> Option<(usize, usize)> {
    match name {
        "std.task.run" => Some((0, 1)),
        "std.task.run_for" => Some((1, 1)),
        "std.task.run_int" => Some((0, 2)),
        "std.task.run_for_int" => Some((1, 2)),
        _ => None,
    }
}
pub fn validate_syntax(p: &Program) -> Res<()> {
    walk(&p.entry, false, false)?;
    for f in &p.functions {
        if f.asynchronous
            && (f.public
                || f.name == "main"
                || f.params.len() > 1
                || f.params.first().is_some_and(|(_, t)| *t != Some(Ty::Int))
                || f.ret.is_some_and(|t| t != Ty::Unit))
        {
            return Err(err(
                f.s,
                "async fn must be private, take no arguments or one annotated Int, and return Unit",
            ));
        }
        walk(&f.body, f.asynchronous, f.asynchronous)?;
    }
    Ok(())
}
#[derive(Default)]
struct CpuScan {
    loops: bool,
    array_loop: bool,
    calls: BTreeSet<String>,
}
impl CpuScan {
    fn expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Call(n, v) => {
                self.calls.insert(n.clone());
                for a in v {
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
                StmtKind::Let(_, _, _, _, e)
                | StmtKind::Unpack(_, e)
                | StmtKind::Assign(_, _, e)
                | StmtKind::SetField(_, _, e)
                | StmtKind::Expr(e)
                | StmtKind::Await(e)
                | StmtKind::AwaitRecv(_, _, _, e) => self.expr(e),
                StmtKind::SetPlace(_, steps, e) => {
                    for step in steps {
                        if let PlaceStep::Index(i) = step {
                            self.expr(i)
                        }
                    }
                    self.expr(e);
                }
                StmtKind::SetIndex(_, a, b) => {
                    self.expr(a);
                    self.expr(b);
                }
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
                StmtKind::Borrow(_, _, _, b) => self.stmts(b),
                StmtKind::While(c, b) => {
                    self.loops = true;
                    self.expr(c);
                    self.stmts(b);
                }
                StmtKind::For(_, a, b, body) => {
                    self.loops = true;
                    self.expr(a);
                    self.expr(b);
                    self.stmts(body);
                }
                StmtKind::ForEach(_, a, body) => {
                    self.loops = true;
                    self.array_loop = true;
                    self.expr(a);
                    self.stmts(body);
                }
            }
        }
    }
}
fn cpu_guard_from(
    p: &Program,
    roots: Vec<String>,
    code: &'static str,
    purpose: &str,
    allow_cooperative_loops: bool,
) -> Res<()> {
    if roots.is_empty() {
        return Ok(());
    }
    let scans: BTreeMap<_, _> = p
        .functions
        .iter()
        .map(|f| {
            let mut s = CpuScan::default();
            s.stmts(&f.body);
            (f.name.clone(), (f.s, s, f.asynchronous))
        })
        .collect();
    let mut seen = BTreeSet::new();
    let mut queue: VecDeque<_> = roots.into_iter().collect();
    while let Some(n) = queue.pop_front() {
        if !seen.insert(n.clone()) {
            continue;
        }
        let (s, scan, asynchronous) = &scans[&n];
        if scan.loops && !(allow_cooperative_loops && *asynchronous && !scan.array_loop) {
            return Err(Error::at(
                code,
                *s,
                format!("{purpose} may not reach synchronous loops in this bounded-step subset"),
            ));
        }
        for c in &scan.calls {
            if scans.contains_key(c) {
                queue.push_back(c.clone());
            }
        }
    }
    let mut indeg: BTreeMap<_, usize> = seen.iter().map(|n| (n.clone(), 0)).collect();
    for n in &seen {
        for c in &scans[n].1.calls {
            if let Some(x) = indeg.get_mut(c) {
                *x += 1;
            }
        }
    }
    let mut work: VecDeque<_> = indeg
        .iter()
        .filter(|(_, d)| **d == 0)
        .map(|(n, _)| n.clone())
        .collect();
    let mut count = 0;
    while let Some(n) = work.pop_front() {
        count += 1;
        for c in &scans[&n].1.calls {
            if let Some(d) = indeg.get_mut(c) {
                *d -= 1;
                if *d == 0 {
                    work.push_back(c.clone());
                }
            }
        }
    }
    if count != seen.len() {
        return Err(Error::at(
            code,
            Span::default(),
            format!("{purpose} may not reach recursive call chains in this bounded-step subset"),
        ));
    }
    Ok(())
}
fn cpu_guard(p: &Program) -> Res<()> {
    cpu_guard_from(
        p,
        p.functions
            .iter()
            .filter(|f| f.asynchronous)
            .map(|f| f.name.clone())
            .collect(),
        "TERN-E0220",
        "async task",
        true,
    )
}
pub fn validate_transaction_cpu(p: &Program, roots: Vec<String>) -> Res<()> {
    cpu_guard_from(p, roots, "TERN-E0241", "transaction callback", false)
}
/// Cooperative while/range loops suspend at every continuing backedge;
/// conditional and match branches can suspend through their nested statements.
pub(crate) fn has_suspend(body: &[Stmt]) -> bool {
    body.iter().any(|st| match &st.kind {
        StmtKind::Await(_) | StmtKind::AwaitRecv(..) | StmtKind::While(..) | StmtKind::For(..) => {
            true
        }
        StmtKind::If(_, a, b) => has_suspend(a) || has_suspend(b),
        StmtKind::Match(_, arms) => arms.iter().any(|arm| has_suspend(&arm.body)),
        _ => false,
    })
}
#[derive(Default)]
pub(crate) struct TaskFramePlan {
    pub(crate) cells: usize,
    pub(crate) suspensions: usize,
    pub(crate) aggregate_words: HashMap<Ty, usize>,
    pub(crate) owns_heap: bool,
    pub(crate) io_tokens: usize,
}
impl TaskFramePlan {
    fn reserve(&mut self, t: Ty, span: Span, layouts: &mut Layouts<'_>) -> Res<()> {
        let direct_owner = matches!(t, Ty::Text | Ty::List(_));
        if !t.is_copy_value() && !direct_owner {
            return Err(err(span, "persistent async locals must be copyable or direct Text/List owners; nested/loan await frames are not supported"));
        }
        self.owns_heap |= direct_owner;
        let words = if t.is_aggregate() {
            // The same target-independent alignment/size bound used for
            // ordinary LLVM stack layouts; even zero-sized values reserve a
            // distinct aligned word. The runtime still allocates u64 slots.
            let words = layouts.checked(t, span)?.words.max(1);
            self.aggregate_words.insert(t, words);
            words
        } else {
            1
        };
        self.cells = self.cells.saturating_add(words);
        Ok(())
    }
    fn scan(
        &mut self,
        body: &[Stmt],
        persistent: bool,
        a: &Analysis,
        layouts: &mut Layouts<'_>,
    ) -> Res<()> {
        for st in body {
            match &st.kind {
                StmtKind::Let(_, _, _, _, e) | StmtKind::AwaitRecv(_, _, _, e) if persistent => {
                    self.reserve(a.expr[e.id], st.s, layouts)?;
                    if matches!(&st.kind, StmtKind::AwaitRecv(..))
                        && matches!(&e.kind,ExprKind::Call(n,_) if n=="std.fs.read_int_for")
                    {
                        self.cells = self.cells.saturating_add(1);
                        self.io_tokens += 1;
                    }
                }
                _ => {}
            }
            match &st.kind {
                StmtKind::Await(_) | StmtKind::AwaitRecv(..) => self.suspensions += 1,
                StmtKind::While(_, body) => {
                    self.suspensions += 1;
                    self.scan(body, has_suspend(body), a, layouts)?;
                }
                StmtKind::For(_, _, _, body) => {
                    self.suspensions += 1;
                    self.cells += 2; // Persistent index and once-evaluated end bound.
                    self.scan(body, true, a, layouts)?;
                }
                StmtKind::If(_, yes, no) => {
                    self.scan(yes, has_suspend(yes), a, layouts)?;
                    self.scan(no, has_suspend(no), a, layouts)?;
                }
                StmtKind::Match(e, arms) => {
                    for arm in arms {
                        let persists = has_suspend(&arm.body);
                        if persists && arm.binding.as_deref().is_some_and(|n| n != "_") {
                            let payload = match (a.expr[e.id], arm.variant.as_str()) {
                                (Ty::Option(t), "Some") => t.ty(),
                                (Ty::Result(t, _), "Ok") | (Ty::Result(_, t), "Err") => t.ty(),
                                _ => return Err(err(arm.s, "invalid async match payload")),
                            };
                            self.reserve(payload, arm.s, layouts)?;
                        }
                        self.scan(&arm.body, persists, a, layouts)?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
    pub(crate) fn new(f: &Function, a: &Analysis, layouts: &mut Layouts<'_>) -> Res<Self> {
        let mut plan = Self::default();
        plan.scan(&f.body, true, a, layouts)?;
        if plan.suspensions > 1024 {
            return Err(err(f.s, "too many suspension sites"));
        }
        if plan.cells > 256 {
            return Err(err(f.s, "too many persistent task locals"));
        }
        Ok(plan)
    }
}
pub fn validate_typed(p: &Program, a: &Analysis) -> Res<()> {
    cpu_guard(p)?;
    let report = effects::analyze(p);
    let mut layouts = Layouts::new(&p.records)?;
    for f in &p.functions {
        if !f.asynchronous {
            continue;
        }
        if report.blocking_in_task(&f.name) {
            return Err(err(f.s,"async tasks cannot use blocking HTTP/database/UI/input or nested task groups (including transitively)"));
        }
        TaskFramePlan::new(f, a, &mut layouts)?;
    }
    Ok(())
}
