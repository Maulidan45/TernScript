//! Experimental resource control-flow validation, independent of LLVM.
//! Owning variant AST lowering consumes this verifier; LLVM lowering remains separate.
use crate::affine_shape::{Leaf, Node, Shape};
use std::collections::{BTreeMap, VecDeque};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Payload {
    Text,
    IntList,
    FloatList,
    BoolList,
    Nested(Shape),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScalarPayload {
    Int,
    Float,
    Bool,
    String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VariantKind {
    Owner(Payload),
    Scalar(ScalarPayload),
}
impl VariantKind {
    pub fn owner(self) -> Option<Payload> {
        if let Self::Owner(p) = self {
            Some(p)
        } else {
            None
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Owner(Payload),
    Option(Payload),
    Result(VariantKind, VariantKind),
    Record(usize),
}
impl Payload {
    fn valid(self) -> bool {
        !matches!(self,Self::Nested(s) if matches!(s.node(),Node::Leaf(_)))
    }
    pub fn kind(self) -> Kind {
        if let Self::Nested(s) = self {
            fn sub(s: Shape) -> Payload {
                match s.node() {
                    Node::Leaf(Leaf::Text) => Payload::Text,
                    Node::Leaf(Leaf::IntList) => Payload::IntList,
                    Node::Leaf(Leaf::FloatList) => Payload::FloatList,
                    Node::Leaf(Leaf::BoolList) => Payload::BoolList,
                    _ => Payload::Nested(s),
                }
            }
            fn variant(s: Shape) -> VariantKind {
                match s.node() {
                    Node::Leaf(Leaf::Int) => VariantKind::Scalar(ScalarPayload::Int),
                    Node::Leaf(Leaf::Float) => VariantKind::Scalar(ScalarPayload::Float),
                    Node::Leaf(Leaf::Bool) => VariantKind::Scalar(ScalarPayload::Bool),
                    Node::Leaf(Leaf::String) => VariantKind::Scalar(ScalarPayload::String),
                    _ => VariantKind::Owner(sub(s)),
                }
            }
            match s.node() {
                Node::Option(p) => Kind::Option(sub(p)),
                Node::Result(a, b) => Kind::Result(variant(a), variant(b)),
                Node::Leaf(_) => Kind::Owner(self), // malformed graph rejected before execution
            }
        } else {
            Kind::Owner(self)
        }
    }
}
impl Payload {
    fn shape(self) -> Shape {
        match self {
            Self::Text => Shape::leaf(Leaf::Text),
            Self::IntList => Shape::leaf(Leaf::IntList),
            Self::FloatList => Shape::leaf(Leaf::FloatList),
            Self::BoolList => Shape::leaf(Leaf::BoolList),
            Self::Nested(s) => s,
        }
    }
}
impl VariantKind {
    fn shape(self) -> Shape {
        match self {
            Self::Owner(p) => p.shape(),
            Self::Scalar(s) => Shape::leaf(match s {
                ScalarPayload::Int => Leaf::Int,
                ScalarPayload::Float => Leaf::Float,
                ScalarPayload::Bool => Leaf::Bool,
                ScalarPayload::String => Leaf::String,
            }),
        }
    }
}
impl Kind {
    fn valid(self) -> bool {
        match self {
            Kind::Owner(p) => p.valid() && !matches!(p, Payload::Nested(_)),
            Kind::Option(p) => p.valid() && Shape::option(p.shape()).is_ok(),
            Kind::Record(id) => id < 1024,
            Kind::Result(a, b) => {
                [a.owner(), b.owner()]
                    .into_iter()
                    .flatten()
                    .all(Payload::valid)
                    && Shape::result(a.shape(), b.shape()).is_ok()
            }
        }
    }
}
pub const NO_FIELD: u16 = u16::MAX;
pub type FieldSlots = [u16; 16];
#[derive(Clone, Copy, Debug)]
pub enum Op {
    Receive(usize),
    None(usize),
    Some {
        owner: usize,
        option: usize,
    },
    MakeResult {
        result: usize,
        ok: bool,
        owner: Option<usize>,
    },
    MakeRecord {
        record: usize,
        fields: FieldSlots,
    },
    UnpackRecord {
        record: usize,
        fields: FieldSlots,
    },
    Move {
        from: usize,
        to: usize,
    },
    Drop(usize),
    TransferOut(usize),
}
#[derive(Clone, Copy, Debug)]
pub enum End {
    Goto(usize),
    Branch(usize, usize),
    Match {
        option: usize,
        payload: usize,
        some: usize,
        none: usize,
    },
    MatchResult {
        result: usize,
        ok_payload: Option<usize>,
        err_payload: Option<usize>,
        ok: usize,
        err: usize,
    },
    Return,
}
#[derive(Debug)]
pub struct Block {
    pub ops: Vec<Op>,
    pub end: End,
}
#[derive(Debug)]
pub struct Graph {
    pub slots: Vec<Kind>,
    pub blocks: Vec<Block>,
    pub records: BTreeMap<usize, Vec<VariantKind>>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Budget,
    Slot,
    Edge,
    Kind,
    AlreadyLive,
    Unavailable,
    Join,
    Leak,
    Unreachable,
}
impl Graph {
    pub fn verify(&self) -> Result<(), Fault> {
        if self.slots.len() > 512 || self.blocks.is_empty() || self.blocks.len() > 1024 {
            return Err(Fault::Budget);
        }
        if self
            .slots
            .iter()
            .any(|k| !k.valid() || matches!(k,Kind::Record(id) if !self.records.contains_key(id)))
        {
            return Err(Fault::Kind);
        }
        for (id, fields) in &self.records {
            if *id >= 1024
                || fields.is_empty()
                || fields.len() > 16
                || !fields.iter().any(|p| p.owner().is_some())
                || fields.iter().filter_map(|p| p.owner()).any(|p| !p.valid())
                || fields.iter().map(|p| p.shape().stack_words()).sum::<u32>() > 64
            {
                return Err(Fault::Kind);
            }
        }
        let mut op_count = 0usize;
        for block in &self.blocks {
            op_count = op_count.checked_add(block.ops.len()).ok_or(Fault::Budget)?;
            if op_count > 65_536 {
                return Err(Fault::Budget);
            }
        }
        let kind = |slot: usize| self.slots.get(slot).copied().ok_or(Fault::Slot);
        let init = |state: &mut [bool], slot: usize| -> Result<(), Fault> {
            let live = state.get_mut(slot).ok_or(Fault::Slot)?;
            if *live {
                return Err(Fault::AlreadyLive);
            }
            *live = true;
            Ok(())
        };
        let take = |state: &mut [bool], slot: usize| -> Result<(), Fault> {
            let live = state.get_mut(slot).ok_or(Fault::Slot)?;
            if !*live {
                return Err(Fault::Unavailable);
            }
            *live = false;
            Ok(())
        };
        let mut incoming = vec![None; self.blocks.len()];
        incoming[0] = Some(vec![false; self.slots.len()]);
        let mut queue = VecDeque::from([0]);
        while let Some(id) = queue.pop_front() {
            let block = &self.blocks[id];
            let mut state = incoming[id].as_ref().expect("queued state").clone();
            for op in &block.ops {
                match *op {
                    Op::Receive(s) => init(&mut state, s)?,
                    Op::None(s) => {
                        if !matches!(kind(s)?, Kind::Option(_)) {
                            return Err(Fault::Kind);
                        }
                        init(&mut state, s)?;
                    }
                    Op::Some { owner, option } => {
                        match (kind(owner)?, kind(option)?) {
                            (a, Kind::Option(b)) if a == b.kind() => {}
                            _ => return Err(Fault::Kind),
                        }
                        take(&mut state, owner)?;
                        init(&mut state, option)?;
                    }
                    Op::MakeResult { result, ok, owner } => {
                        let Kind::Result(a, b) = kind(result)? else {
                            return Err(Fault::Kind);
                        };
                        let expected = (if ok { a } else { b }).owner();
                        match (expected, owner) {
                            (Some(p), Some(s)) if kind(s)? == p.kind() => take(&mut state, s)?,
                            (None, None) => {}
                            _ => return Err(Fault::Kind),
                        }
                        init(&mut state, result)?;
                    }
                    Op::MakeRecord { record, fields } | Op::UnpackRecord { record, fields } => {
                        let Kind::Record(id) = kind(record)? else {
                            return Err(Fault::Kind);
                        };
                        let expected = &self.records[&id];
                        let unpack = matches!(*op, Op::UnpackRecord { .. });
                        // Every owner field has its exact slot, no scalar or
                        // absent field may introduce an extra resource.
                        for (i, slot) in fields.into_iter().enumerate() {
                            let owner = expected.get(i).and_then(|p| p.owner());
                            match (owner, slot) {
                                (None, NO_FIELD) => {}
                                (Some(p), s) if s != NO_FIELD && kind(s as usize)? == p.kind() => {}
                                _ => return Err(Fault::Kind),
                            }
                        }
                        if unpack {
                            take(&mut state, record)?;
                        }
                        for s in fields.into_iter().filter(|s| *s != NO_FIELD) {
                            if unpack {
                                init(&mut state, s as usize)?;
                            } else {
                                take(&mut state, s as usize)?;
                            }
                        }
                        if !unpack {
                            init(&mut state, record)?;
                        }
                    }
                    Op::Move { from, to } => {
                        if from == to || kind(from)? != kind(to)? {
                            return Err(Fault::Kind);
                        }
                        take(&mut state, from)?;
                        init(&mut state, to)?;
                    }
                    Op::Drop(s) | Op::TransferOut(s) => take(&mut state, s)?,
                }
            }
            let mut edge = |target: usize, state: &[bool]| -> Result<(), Fault> {
                let input = incoming.get_mut(target).ok_or(Fault::Edge)?;
                match input {
                    Some(previous) if previous.as_slice() != state => Err(Fault::Join),
                    Some(_) => Ok(()),
                    None => {
                        *input = Some(state.to_vec());
                        queue.push_back(target);
                        Ok(())
                    }
                }
            };
            match block.end {
                End::Goto(target) => edge(target, &state)?,
                End::Branch(a, b) => {
                    edge(a, &state)?;
                    edge(b, &state)?;
                }
                End::Match {
                    option,
                    payload,
                    some,
                    none,
                } => {
                    match (kind(option)?, kind(payload)?) {
                        (Kind::Option(a), b) if a.kind() == b => {}
                        _ => return Err(Fault::Kind),
                    }
                    take(&mut state, option)?;
                    if state[payload] {
                        return Err(Fault::AlreadyLive);
                    }
                    edge(none, &state)?;
                    init(&mut state, payload)?;
                    edge(some, &state)?;
                }
                End::MatchResult {
                    result,
                    ok_payload,
                    err_payload,
                    ok,
                    err,
                } => {
                    let Kind::Result(a, b) = kind(result)? else {
                        return Err(Fault::Kind);
                    };
                    if ok_payload.is_some() && ok_payload == err_payload {
                        return Err(Fault::Kind);
                    }
                    for (expected, slot) in [(a.owner(), ok_payload), (b.owner(), err_payload)] {
                        match (expected, slot) {
                            (Some(p), Some(s)) if kind(s)? == p.kind() => {
                                if state[s] {
                                    return Err(Fault::AlreadyLive);
                                }
                            }
                            (None, None) => {}
                            _ => return Err(Fault::Kind),
                        }
                    }
                    take(&mut state, result)?;
                    let mut ok_state = state.clone();
                    if let Some(slot) = ok_payload {
                        init(&mut ok_state, slot)?;
                    }
                    if let Some(slot) = err_payload {
                        init(&mut state, slot)?;
                    }
                    edge(ok, &ok_state)?;
                    edge(err, &state)?;
                }
                End::Return => {
                    if state.iter().any(|live| *live) {
                        return Err(Fault::Leak);
                    }
                }
            }
        }
        if incoming.iter().any(Option::is_none) {
            return Err(Fault::Unreachable);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const T: Kind = Kind::Owner(Payload::Text);
    const O: Kind = Kind::Option(Payload::Text);
    fn b(ops: &[Op], end: End) -> Block {
        Block {
            ops: ops.to_vec(),
            end,
        }
    }
    fn g(slots: &[Kind], blocks: Vec<Block>) -> Graph {
        Graph {
            slots: slots.to_vec(),
            blocks,
            records: BTreeMap::new(),
        }
    }
    #[test]
    fn some_and_none_are_both_consumed() {
        let graph = g(
            &[T, O, T],
            vec![
                b(
                    &[
                        Op::Receive(0),
                        Op::Some {
                            owner: 0,
                            option: 1,
                        },
                    ],
                    End::Match {
                        option: 1,
                        payload: 2,
                        some: 1,
                        none: 2,
                    },
                ),
                b(&[Op::Drop(2)], End::Goto(3)),
                b(&[], End::Goto(3)),
                b(&[], End::Return),
            ],
        );
        assert_eq!(graph.verify(), Ok(()));
    }
    #[test]
    fn prevents_double_drop() {
        assert_eq!(
            g(
                &[O],
                vec![b(&[Op::None(0), Op::Drop(0), Op::Drop(0)], End::Return)]
            )
            .verify(),
            Err(Fault::Unavailable)
        );
    }
    #[test]
    fn prevents_wrong_payload() {
        assert_eq!(
            g(
                &[T, Kind::Option(Payload::BoolList)],
                vec![b(
                    &[
                        Op::Receive(0),
                        Op::Some {
                            owner: 0,
                            option: 1
                        }
                    ],
                    End::Return
                )]
            )
            .verify(),
            Err(Fault::Kind)
        );
    }
    #[test]
    fn prevents_overwrite() {
        assert_eq!(
            g(&[O], vec![b(&[Op::None(0), Op::None(0)], End::Return)]).verify(),
            Err(Fault::AlreadyLive)
        );
    }
    #[test]
    fn prevents_leak() {
        assert_eq!(
            g(&[O], vec![b(&[Op::None(0)], End::Return)]).verify(),
            Err(Fault::Leak)
        );
    }
    #[test]
    fn rejects_inconsistent_join() {
        assert_eq!(
            g(
                &[O],
                vec![
                    b(&[Op::None(0)], End::Branch(1, 2)),
                    b(&[Op::Drop(0)], End::Goto(3)),
                    b(&[], End::Goto(3)),
                    b(&[], End::Return)
                ]
            )
            .verify(),
            Err(Fault::Join)
        );
    }
    #[test]
    fn accepts_invariant_loop() {
        assert_eq!(
            g(
                &[O],
                vec![
                    b(&[Op::Receive(0)], End::Goto(1)),
                    b(&[], End::Branch(2, 3)),
                    b(&[Op::Drop(0), Op::None(0)], End::Goto(1)),
                    b(&[Op::TransferOut(0)], End::Return)
                ]
            )
            .verify(),
            Ok(())
        );
    }
    #[test]
    fn rejects_changed_loop_state() {
        assert_eq!(
            g(
                &[O],
                vec![
                    b(&[Op::None(0)], End::Goto(1)),
                    b(&[Op::Drop(0)], End::Goto(1))
                ]
            )
            .verify(),
            Err(Fault::Join)
        );
    }
    #[test]
    fn validates_malformed_edges_and_slots() {
        assert_eq!(
            g(&[], vec![b(&[], End::Goto(1))]).verify(),
            Err(Fault::Edge)
        );
        assert_eq!(
            g(&[], vec![b(&[Op::Receive(0)], End::Return)]).verify(),
            Err(Fault::Slot)
        );
        assert_eq!(
            g(&[], vec![b(&[], End::Return), b(&[], End::Return)]).verify(),
            Err(Fault::Unreachable)
        );
    }
    #[test]
    fn validates_move_kind_and_transfer() {
        assert_eq!(
            g(
                &[O, O],
                vec![b(
                    &[
                        Op::Receive(0),
                        Op::Move { from: 0, to: 1 },
                        Op::TransferOut(1)
                    ],
                    End::Return
                )]
            )
            .verify(),
            Ok(())
        );
        assert_eq!(
            g(
                &[O, T],
                vec![b(
                    &[Op::Receive(0), Op::Move { from: 0, to: 1 }],
                    End::Return
                )]
            )
            .verify(),
            Err(Fault::Kind)
        );
    }
    #[test]
    fn bounds_graph_size() {
        assert_eq!(
            g(&[T; 513], vec![b(&[], End::Return)]).verify(),
            Err(Fault::Budget)
        );
        assert_eq!(
            g(&[], (0..1025).map(|_| b(&[], End::Return)).collect()).verify(),
            Err(Fault::Budget)
        );
    }
    #[test]
    fn exhaustive_branch_pairs_against_direct_state_model() {
        let ops = [
            Op::Receive(0),
            Op::Receive(1),
            Op::None(0),
            Op::None(1),
            Op::Drop(0),
            Op::Drop(1),
            Op::Move { from: 0, to: 1 },
            Op::Move { from: 1, to: 0 },
        ];
        let run = |seq: &[usize]| {
            let mut state = 0_u8;
            for op in seq {
                let (bit, set, clear) = match op {
                    0 | 2 => (1, true, false),
                    1 | 3 => (2, true, false),
                    4 => (1, false, true),
                    5 => (2, false, true),
                    6 if state == 1 => {
                        state = 2;
                        continue;
                    }
                    7 if state == 2 => {
                        state = 1;
                        continue;
                    }
                    _ => return None,
                };
                if set && state & bit != 0 || clear && state & bit == 0 {
                    return None;
                }
                if set {
                    state |= bit;
                } else {
                    state &= !bit;
                }
            }
            Some(state)
        };
        let mut seqs = vec![];
        for a in 0..8 {
            seqs.push(vec![a]);
            for b in 0..8 {
                seqs.push(vec![a, b]);
            }
        }
        assert_eq!(seqs.len(), 72);
        for a in &seqs {
            for bseq in &seqs {
                let x = run(a);
                let y = run(bseq);
                let expected = x.is_some() && x == y;
                let cleanup = (0..2)
                    .filter(|i| x.is_some_and(|bits| bits & (1 << i) != 0))
                    .map(Op::Drop)
                    .collect::<Vec<_>>();
                let aa = a.iter().map(|i| ops[*i]).collect::<Vec<_>>();
                let bb = bseq.iter().map(|i| ops[*i]).collect::<Vec<_>>();
                let graph = g(
                    &[O, O],
                    vec![
                        b(&[], End::Branch(1, 2)),
                        b(&aa, End::Goto(3)),
                        b(&bb, End::Goto(3)),
                        b(&cleanup, End::Return),
                    ],
                );
                assert_eq!(graph.verify().is_ok(), expected, "{a:?} {bseq:?}");
            }
        }
    }
    const TEXT_INT: Kind = Kind::Result(
        VariantKind::Owner(Payload::Text),
        VariantKind::Scalar(ScalarPayload::Int),
    );
    const INT_TEXT: Kind = Kind::Result(
        VariantKind::Scalar(ScalarPayload::Int),
        VariantKind::Owner(Payload::Text),
    );
    const BOTH: Kind = Kind::Result(
        VariantKind::Owner(Payload::Text),
        VariantKind::Owner(Payload::IntList),
    );
    fn result_match(result: usize, ok_payload: Option<usize>, err_payload: Option<usize>) -> End {
        End::MatchResult {
            result,
            ok_payload,
            err_payload,
            ok: 1,
            err: 2,
        }
    }
    #[test]
    fn owning_result_both_arms_transfer_exact_types() {
        let a = g(
            &[T, BOTH, T, Kind::Owner(Payload::IntList)],
            vec![
                b(
                    &[
                        Op::Receive(0),
                        Op::MakeResult {
                            result: 1,
                            ok: true,
                            owner: Some(0),
                        },
                    ],
                    result_match(1, Some(2), Some(3)),
                ),
                b(&[Op::TransferOut(2)], End::Goto(3)),
                b(&[Op::Drop(3)], End::Goto(3)),
                b(&[], End::Return),
            ],
        );
        assert_eq!(a.verify(), Ok(()));
    }
    #[test]
    fn result_scalar_arm_has_no_owner() {
        let a = g(
            &[TEXT_INT, T],
            vec![
                b(
                    &[Op::MakeResult {
                        result: 0,
                        ok: false,
                        owner: None,
                    }],
                    result_match(0, Some(1), None),
                ),
                b(&[Op::Drop(1)], End::Return),
                b(&[], End::Return),
            ],
        );
        assert_eq!(a.verify(), Ok(()));
        let bgraph = g(
            &[INT_TEXT, T],
            vec![
                b(
                    &[Op::MakeResult {
                        result: 0,
                        ok: true,
                        owner: None,
                    }],
                    result_match(0, None, Some(1)),
                ),
                b(&[], End::Return),
                b(&[Op::Drop(1)], End::Return),
            ],
        );
        assert_eq!(bgraph.verify(), Ok(()));
    }
    #[test]
    fn result_rejects_missing_wrong_and_scalar_owner() {
        for (ok, owner) in [(true, None), (true, Some(1)), (false, Some(0))] {
            let a = g(
                &[T, Kind::Owner(Payload::IntList), TEXT_INT],
                vec![b(
                    &[
                        Op::Receive(0),
                        Op::Receive(1),
                        Op::MakeResult {
                            result: 2,
                            ok,
                            owner,
                        },
                    ],
                    End::Return,
                )],
            );
            assert_eq!(a.verify(), Err(Fault::Kind));
        }
    }
    #[test]
    fn result_rejects_malformed_match_slots() {
        for (ok, err) in [(None, None), (Some(1), Some(1)), (Some(2), None)] {
            let a = g(
                &[TEXT_INT, T, Kind::Owner(Payload::BoolList)],
                vec![
                    b(&[Op::Receive(0)], result_match(0, ok, err)),
                    b(&[], End::Return),
                    b(&[], End::Return),
                ],
            );
            assert_eq!(a.verify(), Err(Fault::Kind));
        }
    }
    #[test]
    fn result_move_shape_includes_scalar_kind() {
        let text_bool = Kind::Result(
            VariantKind::Owner(Payload::Text),
            VariantKind::Scalar(ScalarPayload::Bool),
        );
        let a = g(
            &[TEXT_INT, text_bool],
            vec![b(
                &[Op::Receive(0), Op::Move { from: 0, to: 1 }],
                End::Return,
            )],
        );
        assert_eq!(a.verify(), Err(Fault::Kind));
    }
    #[test]
    fn result_rejects_unconsumed_payload_and_double_result_move() {
        let a = g(
            &[TEXT_INT, T],
            vec![
                b(&[Op::Receive(0)], result_match(0, Some(1), None)),
                b(&[], End::Return),
                b(&[], End::Return),
            ],
        );
        assert_eq!(a.verify(), Err(Fault::Leak));
        let twice = g(
            &[TEXT_INT, TEXT_INT, TEXT_INT],
            vec![b(
                &[
                    Op::Receive(0),
                    Op::Move { from: 0, to: 1 },
                    Op::Move { from: 0, to: 2 },
                ],
                End::Return,
            )],
        );
        assert_eq!(twice.verify(), Err(Fault::Unavailable));
    }
    #[test]
    fn nested_match_preserves_exact_resource_until_consumed() {
        let p = Payload::Nested(
            Shape::result(Shape::leaf(Leaf::Text), Shape::leaf(Leaf::Int)).unwrap(),
        );
        let nested = Kind::Option(p);
        let graph = g(
            &[TEXT_INT, nested, TEXT_INT, T],
            vec![
                b(
                    &[
                        Op::Receive(0),
                        Op::Some {
                            owner: 0,
                            option: 1,
                        },
                    ],
                    End::Match {
                        option: 1,
                        payload: 2,
                        some: 1,
                        none: 2,
                    },
                ),
                b(
                    &[],
                    End::MatchResult {
                        result: 2,
                        ok_payload: Some(3),
                        err_payload: None,
                        ok: 3,
                        err: 2,
                    },
                ),
                b(&[], End::Return),
                b(&[Op::Drop(3)], End::Return),
            ],
        );
        assert_eq!(graph.verify(), Ok(()));
        let wrong = Kind::Result(
            VariantKind::Owner(Payload::Text),
            VariantKind::Scalar(ScalarPayload::Bool),
        );
        let graph = g(
            &[wrong, nested],
            vec![b(
                &[
                    Op::Receive(0),
                    Op::Some {
                        owner: 0,
                        option: 1,
                    },
                ],
                End::Return,
            )],
        );
        assert_eq!(graph.verify(), Err(Fault::Kind));
    }
    #[test]
    fn invalid_nested_resource_kinds_rejected() {
        let leaf = Payload::Nested(Shape::leaf(Leaf::Text));
        let mut deep = Shape::leaf(Leaf::Text);
        for _ in 1..8 {
            deep = Shape::option(deep).unwrap();
        }
        for kind in [
            Kind::Option(leaf),
            Kind::Owner(Payload::Nested(deep)),
            Kind::Option(Payload::Nested(deep)),
        ] {
            let graph = g(&[kind], vec![b(&[], End::Return)]);
            assert_eq!(graph.verify(), Err(Fault::Kind));
        }
    }
    #[test]
    fn owning_record_exact_construct_unpack_and_cleanup() {
        let record = Kind::Record(3);
        let mut fields = [NO_FIELD; 16];
        fields[0] = 0;
        fields[2] = 1;
        let mut unpack = [NO_FIELD; 16];
        unpack[0] = 3;
        unpack[2] = 4;
        let mut graph = g(
            &[T, O, record, T, O],
            vec![b(
                &[
                    Op::Receive(0),
                    Op::Receive(1),
                    Op::MakeRecord { record: 2, fields },
                    Op::UnpackRecord {
                        record: 2,
                        fields: unpack,
                    },
                    Op::Drop(3),
                    Op::Drop(4),
                ],
                End::Return,
            )],
        );
        graph.records.insert(
            3,
            vec![
                VariantKind::Owner(Payload::Text),
                VariantKind::Scalar(ScalarPayload::Int),
                VariantKind::Owner(Payload::Nested(
                    Shape::option(Shape::leaf(Leaf::Text)).unwrap(),
                )),
            ],
        );
        assert_eq!(graph.verify(), Ok(()));
    }
    #[test]
    fn owning_record_rejects_wrong_duplicate_missing_resource() {
        let mut graph = g(&[T, T, Kind::Record(2)], vec![]);
        graph.records.insert(
            2,
            vec![
                VariantKind::Owner(Payload::Text),
                VariantKind::Owner(Payload::Text),
            ],
        );
        for (a, b_slot, fault) in [
            (0, 0, Fault::Unavailable),
            (0, NO_FIELD, Fault::Kind),
            (0, 2, Fault::Kind),
        ] {
            let mut fields = [NO_FIELD; 16];
            fields[0] = a;
            fields[1] = b_slot;
            graph.blocks = vec![b(
                &[
                    Op::Receive(0),
                    Op::Receive(1),
                    Op::MakeRecord { record: 2, fields },
                ],
                End::Return,
            )];
            assert_eq!(graph.verify(), Err(fault));
        }
    }
    #[test]
    fn owning_record_rejects_nominal_move_and_unpack_double_use() {
        let layout = vec![VariantKind::Owner(Payload::Text)];
        let mut graph = g(
            &[Kind::Record(0), Kind::Record(1), T],
            vec![b(
                &[Op::Receive(0), Op::Move { from: 0, to: 1 }],
                End::Return,
            )],
        );
        graph.records.insert(0, layout.clone());
        graph.records.insert(1, layout);
        assert_eq!(graph.verify(), Err(Fault::Kind));
        let mut fields = [NO_FIELD; 16];
        fields[0] = 2;
        graph.blocks = vec![b(
            &[
                Op::Receive(0),
                Op::UnpackRecord { record: 0, fields },
                Op::Drop(2),
                Op::UnpackRecord { record: 0, fields },
            ],
            End::Return,
        )];
        assert_eq!(graph.verify(), Err(Fault::Unavailable));
    }
}
