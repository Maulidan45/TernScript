//! Lower typed owning Option and Result operations to a bounded resource CFG.
//! Ordinary Text/List ownership is still checked by ownership.rs. The
//! boundary between an owning variant and an ordinary owner has explicit typed
//! Receive/construction and Match/TransferOut operations. LLVM uses its existing
//! AST codegen, not this graph as its IR.
use crate::{
    affine_mir::{
        Block, End, FieldSlots, Graph, Kind, Op, Payload, ScalarPayload, VariantKind, NO_FIELD,
    },
    semantic::Analysis,
    syntax::*,
    Error, Res,
};
use std::collections::{BTreeMap, BTreeSet};

fn payload(t: HeapPayload) -> Payload {
    match t {
        HeapPayload::Text => Payload::Text,
        HeapPayload::Nested(s) => Payload::Nested(s),
        HeapPayload::List(Scalar::Int) => Payload::IntList,
        HeapPayload::List(Scalar::Float) => Payload::FloatList,
        HeapPayload::List(Scalar::Bool) => Payload::BoolList,
        HeapPayload::List(Scalar::String) => unreachable!("invalid List annotation"),
    }
}
fn err(s: Span, msg: impl Into<String>) -> Error {
    Error::at("TERN-E0212", s, msg)
}
fn is_variant(t: Ty) -> bool {
    t.heap_variant() || matches!(t, Ty::OwnerRecord(_))
}
fn variant_payload(p: VariantPayload) -> VariantKind {
    match p {
        VariantPayload::Owner(p) => VariantKind::Owner(payload(p)),
        VariantPayload::Scalar(s) => VariantKind::Scalar(match s {
            Scalar::Int => ScalarPayload::Int,
            Scalar::Float => ScalarPayload::Float,
            Scalar::Bool => ScalarPayload::Bool,
            Scalar::String => ScalarPayload::String,
        }),
    }
}
fn variant_kind(t: Ty) -> Option<Kind> {
    match t {
        Ty::HeapOption(p) => Some(Kind::Option(payload(p))),
        Ty::HeapResult(a, b) => Some(Kind::Result(variant_payload(a), variant_payload(b))),
        Ty::OwnerRecord(id) => Some(Kind::Record(id)),
        _ => None,
    }
}
fn expr_has(e: &Expr, a: &Analysis) -> bool {
    is_variant(a.expr[e.id])
        || match &e.kind {
            ExprKind::Unary(_, x) | ExprKind::Field(x, _) => expr_has(x, a),
            ExprKind::Binary(_, x, y) | ExprKind::Index(x, y) => expr_has(x, a) || expr_has(y, a),
            ExprKind::Call(_, xs) | ExprKind::Array(xs) => xs.iter().any(|x| expr_has(x, a)),
            ExprKind::Record(_, xs) => xs.iter().any(|(_, x)| expr_has(x, a)),
            _ => false,
        }
}
fn body_has(b: &[Stmt], a: &Analysis) -> bool {
    b.iter().any(|st| match &st.kind {
        StmtKind::Let(_, _, _, _, e)
        | StmtKind::Unpack(_, e)
        | StmtKind::Assign(_, _, e)
        | StmtKind::SetField(_, _, e)
        | StmtKind::Expr(e)
        | StmtKind::Await(e)
        | StmtKind::AwaitRecv(_, _, _, e) => expr_has(e, a),
        StmtKind::SetIndex(_, x, y) => expr_has(x, a) || expr_has(y, a),
        StmtKind::SetPlace(_, steps, e) => {
            expr_has(e, a)
                || steps.iter().any(|x| match x {
                    PlaceStep::Index(x) => expr_has(x, a),
                    PlaceStep::Field(_) => false,
                })
        }
        StmtKind::Return(e) => e.as_ref().is_some_and(|e| expr_has(e, a)),
        StmtKind::Borrow(_, _, _, b) => body_has(b, a),
        StmtKind::If(e, b, c) => expr_has(e, a) || body_has(b, a) || body_has(c, a),
        StmtKind::While(e, b) | StmtKind::ForEach(_, e, b) => expr_has(e, a) || body_has(b, a),
        StmtKind::For(_, x, y, b) => expr_has(x, a) || expr_has(y, a) || body_has(b, a),
        StmtKind::Match(e, arms) => expr_has(e, a) || arms.iter().any(|x| body_has(&x.body, a)),
    })
}

#[derive(Clone)]
struct Cursor {
    block: usize,
    live: BTreeSet<usize>,
}
struct Lower<'a> {
    a: &'a Analysis,
    graph: Graph,
    scopes: Vec<BTreeMap<String, usize>>,
    count: usize,
    span: Span,
}
impl<'a> Lower<'a> {
    fn new(a: &'a Analysis, span: Span) -> Self {
        Self {
            a,
            graph: Graph {
                slots: Vec::new(),
                records: a
                    .own_records
                    .iter()
                    .map(|(id, l)| {
                        (
                            *id,
                            l.fields()
                                .iter()
                                .map(|f| {
                                    if let Some(p) = HeapPayload::of(f.ty) {
                                        VariantKind::Owner(payload(p))
                                    } else {
                                        variant_payload(VariantPayload::Scalar(
                                            Scalar::of(f.ty).expect("scalar record field"),
                                        ))
                                    }
                                })
                                .collect(),
                        )
                    })
                    .collect(),
                blocks: vec![Block {
                    ops: Vec::new(),
                    end: End::Return,
                }],
            },
            scopes: vec![BTreeMap::new()],
            count: 0,
            span,
        }
    }
    fn invalid(&self, message: &str) -> Error {
        err(self.span, message)
    }
    fn slot(&mut self, kind: Kind) -> Res<usize> {
        if self.graph.slots.len() >= 512 {
            return Err(self.invalid("owning variant resource slot budget exceeded"));
        }
        let slot = self.graph.slots.len();
        self.graph.slots.push(kind);
        Ok(slot)
    }
    fn new_block(&mut self, live: &BTreeSet<usize>) -> Res<Cursor> {
        if self.graph.blocks.len() >= 1024 {
            return Err(self.invalid("owning variant control-flow block budget exceeded"));
        }
        let block = self.graph.blocks.len();
        self.graph.blocks.push(Block {
            ops: Vec::new(),
            end: End::Return,
        });
        Ok(Cursor {
            block,
            live: live.clone(),
        })
    }
    fn take(&self, c: &mut Cursor, slot: usize) -> Res<()> {
        if !c.live.remove(&slot) {
            return Err(self.invalid("owning variant resource is unavailable"));
        }
        Ok(())
    }
    fn init(&self, c: &mut Cursor, slot: usize) -> Res<()> {
        if !c.live.insert(slot) {
            return Err(self.invalid("owning variant resource already live"));
        }
        Ok(())
    }
    fn op(&mut self, c: &mut Cursor, op: Op) -> Res<()> {
        self.count += 1;
        if self.count > 65_536 {
            return Err(self.invalid("owning variant instruction budget exceeded"));
        }
        match op {
            Op::Receive(s) | Op::None(s) => self.init(c, s)?,
            Op::Some { owner, option } => {
                self.take(c, owner)?;
                self.init(c, option)?;
            }
            Op::MakeResult { result, owner, .. } => {
                if let Some(owner) = owner {
                    self.take(c, owner)?;
                }
                self.init(c, result)?;
            }
            Op::MakeRecord { record, fields } => {
                for s in fields.into_iter().filter(|s| *s != NO_FIELD) {
                    self.take(c, s as usize)?;
                }
                self.init(c, record)?;
            }
            Op::UnpackRecord { record, fields } => {
                self.take(c, record)?;
                for s in fields.into_iter().filter(|s| *s != NO_FIELD) {
                    self.init(c, s as usize)?;
                }
            }
            Op::Move { from, to } => {
                self.take(c, from)?;
                self.init(c, to)?;
            }
            Op::Drop(s) | Op::TransferOut(s) => self.take(c, s)?,
        }
        self.graph.blocks[c.block].ops.push(op);
        Ok(())
    }
    fn end(&mut self, c: &Cursor, end: End) {
        self.graph.blocks[c.block].end = end;
    }
    fn lookup(&self, n: &str) -> Option<usize> {
        self.scopes.iter().rev().find_map(|s| s.get(n).copied())
    }
    fn bind(&mut self, n: &str, slot: usize) {
        self.scopes
            .last_mut()
            .expect("scope")
            .insert(n.into(), slot);
    }
    fn split(&mut self, c: &Cursor) -> Res<(Cursor, Cursor)> {
        let a = self.new_block(&c.live)?;
        let b = self.new_block(&c.live)?;
        self.end(c, End::Branch(a.block, b.block));
        Ok((a, b))
    }
    fn join(&mut self, a: Option<Cursor>, b: Option<Cursor>) -> Res<Option<Cursor>> {
        match (a, b) {
            (Some(a), Some(b)) => {
                if a.live != b.live {
                    return Err(self
                        .invalid("owning variant availability differs across control-flow join"));
                }
                let next = self.new_block(&a.live)?;
                self.end(&a, End::Goto(next.block));
                self.end(&b, End::Goto(next.block));
                Ok(Some(next))
            }
            (a, b) => Ok(a.or(b)),
        }
    }
    fn scalar(&mut self, e: &Expr, c: &mut Cursor) -> Res<()> {
        if self.expr(e, c)?.is_some() {
            return Err(err(e.s, "owning variant requires a consuming context"));
        }
        Ok(())
    }
    fn owner_argument(&mut self, e: &Expr, p: Payload, c: &mut Cursor) -> Res<usize> {
        if matches!(p, Payload::Nested(_)) {
            let slot = self
                .expr(e, c)?
                .ok_or_else(|| self.invalid("nested variant requires consuming payload"))?;
            if self.graph.slots[slot] != p.kind() {
                return Err(self.invalid("nested owning payload shape mismatch"));
            }
            Ok(slot)
        } else {
            self.scalar(e, c)?;
            let slot = self.slot(p.kind())?;
            self.op(c, Op::Receive(slot))?;
            Ok(slot)
        }
    }
    fn expr(&mut self, e: &Expr, c: &mut Cursor) -> Res<Option<usize>> {
        self.span = e.s;
        let ty = self.a.expr[e.id];
        let opt = if let Ty::HeapOption(p) = ty {
            Some(payload(p))
        } else {
            None
        };
        let kind = variant_kind(ty);
        match &e.kind {
            ExprKind::Call(n, args) if kind.is_some() && n == "move" => {
                let ExprKind::Name(name) = &args[0].kind else {
                    return Err(self.invalid("owning variant move requires a named slot"));
                };
                let from = self
                    .lookup(name)
                    .ok_or_else(|| self.invalid("unknown owning variant slot"))?;
                let to = self.slot(kind.unwrap())?;
                self.op(c, Op::Move { from, to })?;
                return Ok(Some(to));
            }
            ExprKind::Call(n, args) if opt.is_some() && n == "Some" => {
                let p = opt.unwrap();
                let owner = self.owner_argument(&args[0], p, c)?;
                let option = self.slot(Kind::Option(p))?;
                self.op(c, Op::Some { owner, option })?;
                return Ok(Some(option));
            }
            ExprKind::Call(n, _) if opt.is_some() && n == "None" => {
                let option = self.slot(Kind::Option(opt.unwrap()))?;
                self.op(c, Op::None(option))?;
                return Ok(Some(option));
            }
            ExprKind::Call(n, args)
                if matches!(kind, Some(Kind::Result(..))) && matches!(n.as_str(), "Ok" | "Err") =>
            {
                let k = kind.unwrap();
                let Kind::Result(a, b) = k else {
                    unreachable!()
                };
                let ok = n == "Ok";
                let owner = if let Some(p) = (if ok { a } else { b }).owner() {
                    Some(self.owner_argument(&args[0], p, c)?)
                } else {
                    self.scalar(&args[0], c)?;
                    None
                };
                let result = self.slot(k)?;
                self.op(c, Op::MakeResult { result, ok, owner })?;
                return Ok(Some(result));
            }
            ExprKind::Call(n, args) => {
                for (i, arg) in args.iter().enumerate() {
                    if let Some(slot) = self.expr(arg, c)? {
                        if self.a.funcs.get(n).and_then(|sig| sig.args.get(i)).copied()
                            != Some(self.a.expr[arg.id])
                        {
                            return Err(err(
                                arg.s,
                                "owning variant call requires a typed consuming formal",
                            ));
                        }
                        self.op(c, Op::TransferOut(slot))?;
                    }
                }
                if let Some(k) = kind {
                    if self.a.funcs.get(n).map(|sig| sig.ret) != Some(ty) {
                        return Err(self.invalid("owning variant result requires a typed function"));
                    }
                    let slot = self.slot(k)?;
                    self.op(c, Op::Receive(slot))?;
                    return Ok(Some(slot));
                }
            }
            ExprKind::Binary(op, x, y) if op == "&&" || op == "||" => {
                self.scalar(x, c)?;
                // Both possible paths are checked; exact availability at
                // their join is required even for currently constant guards.
                let (skip, mut rhs) = self.split(c)?;
                self.scalar(y, &mut rhs)?;
                *c = self
                    .join(Some(skip), Some(rhs))?
                    .expect("expression continues");
            }
            ExprKind::Binary(_, x, y) | ExprKind::Index(x, y) => {
                self.scalar(x, c)?;
                self.scalar(y, c)?;
            }
            ExprKind::Unary(_, x) | ExprKind::Field(x, _) => self.scalar(x, c)?,
            ExprKind::Array(xs) => {
                for x in xs {
                    self.scalar(x, c)?;
                }
            }
            ExprKind::Record(_, xs) => {
                if let Some(Kind::Record(id)) = kind {
                    let layout = self.a.own_records[&id].clone();
                    let mut fields: FieldSlots = [NO_FIELD; 16];
                    for (name, x) in xs {
                        let i = layout
                            .fields()
                            .iter()
                            .position(|f| &f.name == name)
                            .ok_or_else(|| self.invalid("unknown owning record field"))?;
                        let f = &layout.fields()[i];
                        if let Some(p) = HeapPayload::of(f.ty) {
                            fields[i] = self.owner_argument(x, payload(p), c)? as u16;
                        } else {
                            self.scalar(x, c)?;
                        }
                    }
                    let record = self.slot(Kind::Record(id))?;
                    self.op(c, Op::MakeRecord { record, fields })?;
                    return Ok(Some(record));
                }
                for (_, x) in xs {
                    self.scalar(x, c)?;
                }
            }
            _ => {}
        }
        if kind.is_some() {
            Err(err(e.s, "owning variant cannot be copied as a value"))
        } else {
            Ok(None)
        }
    }
    fn cleanup(&mut self, c: &mut Cursor, slots: impl IntoIterator<Item = usize>) -> Res<()> {
        for slot in slots {
            if c.live.contains(&slot) {
                self.op(c, Op::Drop(slot))?;
            }
        }
        Ok(())
    }
    fn ret(&mut self, c: &mut Cursor) -> Res<()> {
        let live = c.live.iter().rev().copied().collect::<Vec<_>>();
        self.cleanup(c, live)?;
        self.end(c, End::Return);
        Ok(())
    }
    fn scoped(&mut self, start: Cursor, body: &[Stmt]) -> Res<Option<Cursor>> {
        self.scoped_bound(start, body, None)
    }
    fn scoped_bound(
        &mut self,
        start: Cursor,
        body: &[Stmt],
        binding: Option<(&str, usize)>,
    ) -> Res<Option<Cursor>> {
        self.scopes.push(BTreeMap::new());
        if let Some((name, slot)) = binding {
            self.bind(name, slot);
        }
        let result = self.stmts(start, body);
        let local = self.scopes.pop().expect("scope");
        let mut c = result?;
        if let Some(c) = &mut c {
            let mut slots = local.values().copied().collect::<Vec<_>>();
            slots.sort_by_key(|slot| std::cmp::Reverse(*slot));
            self.cleanup(c, slots)?;
        }
        Ok(c)
    }
    fn match_arm(
        &mut self,
        mut c: Cursor,
        arm: &MatchArm,
        slot: Option<usize>,
    ) -> Res<Option<Cursor>> {
        let binding = arm.binding.as_ref().filter(|n| n.as_str() != "_");
        if let Some(s) = slot {
            if let Some(n) = binding {
                if !matches!(self.graph.slots[s], Kind::Owner(_)) {
                    return self.scoped_bound(c, &arm.body, Some((n, s)));
                }
                self.op(&mut c, Op::TransferOut(s))?;
            } else {
                self.op(&mut c, Op::Drop(s))?;
            }
        }
        self.scoped(c, &arm.body)
    }
    fn loop_body(&mut self, c: Cursor, guard: Option<&Expr>, body: &[Stmt]) -> Res<Cursor> {
        let mut head = self.new_block(&c.live)?;
        self.end(&c, End::Goto(head.block));
        let header = head.block;
        let baseline = head.live.clone();
        if let Some(guard) = guard {
            self.scalar(guard, &mut head)?;
        }
        if head.live != baseline {
            return Err(self.invalid("owning variant loop guard changes availability"));
        }
        let (take, exit) = self.split(&head)?;
        if let Some(back) = self.scoped(take, body)? {
            if back.live != baseline {
                return Err(
                    self.invalid("owning variant availability differs across loop back edge")
                );
            }
            self.end(&back, End::Goto(header));
        }
        Ok(exit)
    }
    fn stmts(&mut self, mut c: Cursor, body: &[Stmt]) -> Res<Option<Cursor>> {
        for st in body {
            self.span = st.s;
            match &st.kind {
                StmtKind::Let(n, _, _, _, e) => {
                    if let Some(from) = self.expr(e, &mut c)? {
                        let to = self.slot(self.graph.slots[from])?;
                        self.op(&mut c, Op::Move { from, to })?;
                        self.bind(n, to);
                    }
                }
                StmtKind::Unpack(bindings, e) => {
                    let record = self
                        .expr(e, &mut c)?
                        .ok_or_else(|| self.invalid("owning record unpack expects a resource"))?;
                    let Kind::Record(id) = self.graph.slots[record] else {
                        return Err(self.invalid("unpack expects owning record kind"));
                    };
                    let layout = self.a.own_records[&id].clone();
                    let resolved = layout
                        .unpack(bindings)
                        .map_err(|_| self.invalid("invalid owning record unpack fields"))?;
                    let mut fields: FieldSlots = [NO_FIELD; 16];
                    for (i, f) in layout.fields().iter().enumerate() {
                        if let Some(p) = HeapPayload::of(f.ty) {
                            fields[i] = self.slot(payload(p).kind())? as u16;
                        }
                    }
                    self.op(&mut c, Op::UnpackRecord { record, fields })?;
                    for (i, n) in resolved.into_iter().enumerate() {
                        if fields[i] == NO_FIELD {
                            continue;
                        }
                        let slot = fields[i] as usize;
                        if let Some(n) = n {
                            if matches!(self.graph.slots[slot], Kind::Owner(_)) {
                                self.op(&mut c, Op::TransferOut(slot))?;
                            } else {
                                self.bind(n, slot);
                            }
                        } else {
                            self.op(&mut c, Op::Drop(slot))?;
                        }
                    }
                }
                StmtKind::Assign(n, _, e) => {
                    if let Some(from) = self.expr(e, &mut c)? {
                        let to = self.lookup(n).ok_or_else(|| {
                            self.invalid("unknown owning variant assignment slot")
                        })?;
                        self.cleanup(&mut c, [to])?;
                        self.op(&mut c, Op::Move { from, to })?;
                    } else if self.lookup(n).is_some() {
                        return Err(
                            self.invalid("owning variant assignment requires an owning value")
                        );
                    }
                }
                StmtKind::SetIndex(_, x, y) => {
                    self.scalar(x, &mut c)?;
                    self.scalar(y, &mut c)?;
                }
                StmtKind::SetPlace(_, steps, e) => {
                    for step in steps {
                        if let PlaceStep::Index(x) = step {
                            self.scalar(x, &mut c)?;
                        }
                    }
                    self.scalar(e, &mut c)?;
                }
                StmtKind::SetField(_, _, e)
                | StmtKind::Expr(e)
                | StmtKind::Await(e)
                | StmtKind::AwaitRecv(_, _, _, e) => self.scalar(e, &mut c)?,
                StmtKind::Return(e) => {
                    if let Some(e) = e {
                        if let Some(slot) = self.expr(e, &mut c)? {
                            self.op(&mut c, Op::TransferOut(slot))?;
                        }
                    }
                    self.ret(&mut c)?;
                    return Ok(None);
                }
                StmtKind::Borrow(_, _, _, b) => {
                    let Some(next) = self.scoped(c, b)? else {
                        return Ok(None);
                    };
                    c = next;
                }
                StmtKind::If(e, a, b) => {
                    self.scalar(e, &mut c)?;
                    let (a_start, b_start) = self.split(&c)?;
                    let a = self.scoped(a_start, a)?;
                    let b = self.scoped(b_start, b)?;
                    let Some(next) = self.join(a, b)? else {
                        return Ok(None);
                    };
                    c = next;
                }
                StmtKind::Match(e, arms) => {
                    let value = self.expr(e, &mut c)?;
                    let (a, b) = if let Some(option) = value {
                        if let Kind::Result(a, b) = self.graph.slots[option] {
                            let ok_payload = a.owner().map(|p| self.slot(p.kind())).transpose()?;
                            let err_payload = b.owner().map(|p| self.slot(p.kind())).transpose()?;
                            self.take(&mut c, option)?;
                            let mut yes = self.new_block(&c.live)?;
                            let mut no = self.new_block(&c.live)?;
                            if let Some(s) = ok_payload {
                                self.init(&mut yes, s)?;
                            }
                            if let Some(s) = err_payload {
                                self.init(&mut no, s)?;
                            }
                            self.end(
                                &c,
                                End::MatchResult {
                                    result: option,
                                    ok_payload,
                                    err_payload,
                                    ok: yes.block,
                                    err: no.block,
                                },
                            );
                            let a = arms
                                .iter()
                                .find(|arm| arm.variant == "Ok")
                                .ok_or_else(|| self.invalid("missing Ok arm"))?;
                            let b = arms
                                .iter()
                                .find(|arm| arm.variant == "Err")
                                .ok_or_else(|| self.invalid("missing Err arm"))?;
                            (
                                self.match_arm(yes, a, ok_payload)?,
                                self.match_arm(no, b, err_payload)?,
                            )
                        } else {
                            let Kind::Option(p) = self.graph.slots[option] else {
                                return Err(self.invalid("expected owning Option resource"));
                            };
                            let payload = self.slot(p.kind())?;
                            self.take(&mut c, option)?;
                            let none = self.new_block(&c.live)?;
                            let mut some = self.new_block(&c.live)?;
                            self.init(&mut some, payload)?;
                            self.end(
                                &c,
                                End::Match {
                                    option,
                                    payload,
                                    some: some.block,
                                    none: none.block,
                                },
                            );
                            let yes = arms
                                .iter()
                                .find(|arm| arm.variant == "Some")
                                .ok_or_else(|| self.invalid("missing Some arm"))?;
                            let no = arms
                                .iter()
                                .find(|arm| arm.variant == "None")
                                .ok_or_else(|| self.invalid("missing None arm"))?;
                            (
                                self.match_arm(some, yes, Some(payload))?,
                                self.scoped(none, &no.body)?,
                            )
                        }
                    } else {
                        let (a, b) = self.split(&c)?;
                        (
                            self.scoped(a, &arms[0].body)?,
                            self.scoped(b, &arms[1].body)?,
                        )
                    };
                    let Some(next) = self.join(a, b)? else {
                        return Ok(None);
                    };
                    c = next;
                }
                StmtKind::While(e, b) => c = self.loop_body(c, Some(e), b)?,
                StmtKind::For(_, x, y, b) => {
                    self.scalar(x, &mut c)?;
                    self.scalar(y, &mut c)?;
                    c = self.loop_body(c, None, b)?;
                }
                StmtKind::ForEach(_, e, b) => {
                    self.scalar(e, &mut c)?;
                    c = self.loop_body(c, None, b)?;
                }
            }
        }
        Ok(Some(c))
    }
    fn finish(mut self, params: impl IntoIterator<Item = (String, Ty)>, body: &[Stmt]) -> Res<()> {
        let mut c = Cursor {
            block: 0,
            live: BTreeSet::new(),
        };
        for (name, t) in params {
            if let Some(k) = variant_kind(t) {
                let slot = self.slot(k)?;
                self.op(&mut c, Op::Receive(slot))?;
                self.bind(&name, slot);
            }
        }
        if let Some(mut c) = self.stmts(c, body)? {
            self.ret(&mut c)?;
        }
        self.graph.verify().map_err(|fault| {
            self.invalid(&format!("owning variant resource CFG rejected: {fault:?}"))
        })
    }
}

pub fn verify(p: &Program, a: &Analysis) -> Res<()> {
    // Do not subject legacy scalar/copyable programs to this temporary
    // affine-Option graph budget.
    if !a.expr.iter().copied().any(is_variant)
        && !a
            .funcs
            .values()
            .any(|s| is_variant(s.ret) || s.args.iter().copied().any(is_variant))
    {
        return Ok(());
    }
    for f in &p.functions {
        let sig = &a.funcs[&f.name];
        if is_variant(sig.ret) || sig.args.iter().copied().any(is_variant) || body_has(&f.body, a) {
            let params = f
                .params
                .iter()
                .zip(&sig.args)
                .map(|((n, _), t)| (n.clone(), *t));
            Lower::new(a, f.s).finish(params, &f.body)?;
        }
    }
    if body_has(&p.entry, a) {
        Lower::new(a, Span::default()).finish([], &p.entry)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    static ID: AtomicUsize = AtomicUsize::new(0);
    fn check(src: &str) -> Res<()> {
        let root = std::env::temp_dir().join(format!(
            "tern-option-flow-{}-{}",
            std::process::id(),
            ID.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&root).unwrap();
        let file = root.join("main.tern");
        std::fs::write(&file, src).unwrap();
        let p = crate::modules::load_project(&file, Default::default(), None);
        std::fs::remove_dir_all(&root).unwrap();
        let p = p?;
        crate::semantic::analyze(&p).map(|_| ())
    }
    #[test]
    fn rejects_exact_branch_state_disagreement() {
        let e = check("let a:Option<Text> = None()\nif true {let b=move(a)} else {print(0)}")
            .unwrap_err();
        assert!(
            e.message
                .contains("availability differs across control-flow join"),
            "{e}"
        );
    }
    #[test]
    fn rejects_exact_short_circuit_state_disagreement() {
        let e=check("fn f(a:Option<Text>)->Bool{return true}\nlet a:Option<Text> = None()\nassert(true || f(move(a)))").unwrap_err();
        assert!(
            e.message
                .contains("availability differs across control-flow join"),
            "{e}"
        );
    }
    #[test]
    fn early_return_and_matching_branch_availability() {
        check("use std.text\nfn f(a:Option<Text>, b:Bool)->Option<Text>{if b{return move(a)} else {let z=move(a)}\nreturn None()}\nlet a:Option<Text> = f(Some(text.new(\"x\")),true)\nmatch move(a){Some(t)=>{text.print(t)}\nNone=>{print(0)}}").unwrap();
    }
    #[test]
    fn checks_fixed_loop_and_scope_cleanup() {
        check("use std.text\nfn consume(a:Option<Text>){}\nvar a:Option<Text> = None()\nfor i in 0..3 {consume(move(a))\na=Some(text.from_int(i))}\nconsume(move(a))").unwrap();
    }
    #[test]
    fn matches_copyable_variant_containing_option_flow_in_arms() {
        check("fn consume(a:Option<Text>){}\nlet a:Option<Text> = None()\nlet b:Option<Int> = Some(1)\nmatch b {Some(n)=>{consume(move(a))}\nNone=>{consume(move(a))}}").unwrap();
    }
    #[test]
    fn result_exact_branch_and_short_circuit_joins() {
        for src in ["let a:Result<Text,Int> = Err(1)\nif true {let b=move(a)} else {print(0)}", "fn f(a:Result<Text,Int>)->Bool{return true}\nlet a:Result<Text,Int> = Err(1)\nassert(true || f(move(a)))"] {
            let e=check(src).unwrap_err();
            assert!(e.message.contains("availability differs across control-flow join"),"{e}");
        }
    }
    #[test]
    fn result_early_return_and_exact_loop() {
        check("use std.text\nfn f(a:Result<Text,Int>,b:Bool)->Result<Text,Int>{if b{return move(a)} else {let z=move(a)}\nreturn Err(0)}\nfn consume(a:Result<Text,Int>){}\nvar a:Result<Text,Int> = f(Ok(text.new(\"x\")),true)\nfor i in 0..3{consume(move(a))\na=Err(i)}\nconsume(move(a))").unwrap();
    }
    #[test]
    fn result_mixed_with_existing_option() {
        check("use std.text\nlet a:Result<Text,Int> = Ok(text.new(\"x\"))\nlet b:Option<Text> = None()\nmatch move(a){Ok(t)=>{let z:Option<Text> = Some(move(t))}\nErr(n)=>{print(n)}}\nmatch move(b){Some(t)=>{text.print(t)}\nNone=>{print(0)}}").unwrap();
    }
}
