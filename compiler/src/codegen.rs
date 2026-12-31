use crate::{
    resource_ir::{TextOp, TextPlan},
    semantic::{interpolation, Analysis, Part},
    syntax::*,
    Res,
};
use std::collections::HashMap;
fn list_tag(k: Scalar) -> i64 {
    match k {
        Scalar::Int => 0,
        Scalar::Float => 1,
        Scalar::Bool => 2,
        Scalar::String => unreachable!("unsupported list element"),
    }
}
fn irty(t: Ty) -> String {
    match t {
        Ty::Int
        | Ty::Text
        | Ty::TextLoan(..)
        | Ty::List(_)
        | Ty::ListLoan(..)
        | Ty::HeapOption(HeapPayload::Text | HeapPayload::List(_)) => "i64",
        Ty::HeapOption(HeapPayload::Nested(shape)) => {
            return format!("{{ i1, {} }}", irty(HeapPayload::Nested(shape).ty()))
        }
        Ty::Float => "double",
        Ty::Bool => "i1",
        Ty::String => "ptr",
        Ty::Unit => "void",
        Ty::Array(t, n) => return format!("[{n} x {}]", irty(t.ty())),
        Ty::Record(id) | Ty::OwnerRecord(id) => return format!("%tern_record_{id}"),
        Ty::Response => return "{ i64, ptr, i64, i64 }".into(),
        Ty::Owned(t) | Ty::Loan(t, _) => return irty(t.ty()),
        Ty::Option(t) => return format!("{{ i1, {} }}", irty(t.ty())),
        Ty::HeapResult(a, b) => return format!("{{ i1, {}, {} }}", irty(a.ty()), irty(b.ty())),
        Ty::Result(a, b) => return format!("{{ i1, {}, {} }}", irty(a.ty()), irty(b.ty())),
    }
    .into()
}
fn name(n: &str) -> String {
    use std::fmt::Write;
    let mut out = String::from("@tern_");
    for b in n.as_bytes() {
        write!(&mut out, "{b:02x}").unwrap();
    }
    out
}
#[derive(Clone)]
struct Val {
    t: Ty,
    r: String,
}
#[derive(Clone)]
struct Slot {
    t: Ty,
    p: String,
}
const MAX_FRAME_WORDS: usize = 32768;
struct Module {
    wasm: bool,
    windows: bool,
    layout_words: HashMap<Ty, usize>,
    task_slots: HashMap<String, usize>,
    task_cleanup: std::collections::HashSet<String>,
    api_adapters: HashMap<String, String>,
    records: HashMap<usize, RecordDef>,
    globals: Vec<String>,
    strings: HashMap<String, String>,
    funcs: Vec<String>,
}
impl Module {
    fn string(&mut self, s: &str) -> String {
        if let Some(v) = self.strings.get(s) {
            return v.clone();
        }
        let n = format!("@.str{}", self.globals.len());
        let bytes = s.as_bytes();
        use std::fmt::Write;
        let mut lit = String::with_capacity(bytes.len() * 3);
        for b in bytes {
            write!(&mut lit, "\\{b:02X}").unwrap();
        }
        self.globals.push(format!(
            "{n} = private unnamed_addr constant [{} x i8] c\"{lit}\\00\", align 1",
            bytes.len() + 1
        ));
        self.strings.insert(s.into(), n.clone());
        n
    }
}
struct Builder<'a> {
    frame_slots: Option<usize>,
    frame_owners: Vec<(usize, Ty)>,
    frame_io: Vec<usize>,
    persistent_depth: Option<usize>,
    task_state: usize,
    m: &'a mut Module,
    a: &'a Analysis,
    text_plan: &'a TextPlan,
    alloc: String,
    alloc_words: usize,
    body: String,
    seq: usize,
    scopes: Vec<HashMap<String, Slot>>,
    label: String,
    ended: bool,
}
impl<'a> Builder<'a> {
    fn new(m: &'a mut Module, a: &'a Analysis, text_plan: &'a TextPlan) -> Self {
        Self {
            frame_slots: None,
            frame_owners: Vec::new(),
            frame_io: Vec::new(),
            persistent_depth: None,
            task_state: 0,
            m,
            a,
            text_plan,
            alloc: String::new(),
            alloc_words: 0,
            body: String::new(),
            seq: 0,
            scopes: vec![HashMap::new()],
            label: "entry".into(),
            ended: false,
        }
    }
    fn temp(&mut self) -> String {
        self.seq += 1;
        format!("%v{}", self.seq)
    }
    fn list_bits(&mut self, value: &Val) -> String {
        match value.t {
            Ty::Int => value.r.clone(),
            Ty::Float => {
                let r = self.temp();
                self.line(format!("{r} = bitcast double {} to i64", value.r));
                r
            }
            Ty::Bool => {
                let r = self.temp();
                self.line(format!("{r} = zext i1 {} to i64", value.r));
                r
            }
            _ => unreachable!("invalid list item"),
        }
    }
    fn list_decode(&mut self, k: Scalar, bits: String) -> Val {
        let t = k.ty();
        let r = match k {
            Scalar::Int => bits,
            Scalar::Float => {
                let r = self.temp();
                self.line(format!("{r} = bitcast i64 {bits} to double"));
                r
            }
            Scalar::Bool => {
                let r = self.temp();
                self.line(format!("{r} = icmp ne i64 {bits}, 0"));
                r
            }
            Scalar::String => unreachable!(),
        };
        Val { t, r }
    }
    fn lower_list(&mut self, op: TextOp, t: Ty, values: Vec<Val>) -> Val {
        if op == TextOp::ListLive {
            let r = self.temp();
            self.line(format!("{r} = call i64 @tern_list_live()"));
            return Val { t, r };
        }
        if let Some(k) = op.constructor() {
            let kind = list_tag(k);
            let r = self.temp();
            self.line(format!("{r} = call i64 @tern_list_typed_list(i64 {kind})"));
            for v in &values {
                let word = self.list_bits(v);
                self.line(format!(
                    "call void @tern_list_typed_push(i64 {kind}, i64 {r}, i64 {word})"
                ));
            }
            return Val { t, r };
        }
        let k = values[0].t.list_item().expect("checked typed list owner");
        let kind = list_tag(k);
        let owner = &values[0].r;
        let base = format!("i64 {kind}, i64 {owner}");
        match op {
            TextOp::ListTryGet | TextOp::ListTryPop => {
                let len = self.temp();
                self.line(format!("{len} = call i64 @tern_list_typed_len({base})"));
                let condition = if op == TextOp::ListTryGet {
                    let index = &values[1].r;
                    let nonnegative = self.temp();
                    let below = self.temp();
                    let valid = self.temp();
                    self.line(format!("{nonnegative} = icmp sge i64 {index}, 0"));
                    self.line(format!("{below} = icmp slt i64 {index}, {len}"));
                    self.line(format!("{valid} = and i1 {nonnegative}, {below}"));
                    valid
                } else {
                    let nonempty = self.temp();
                    self.line(format!("{nonempty} = icmp sgt i64 {len}, 0"));
                    nonempty
                };
                let yes = self.lbl();
                let no = self.lbl();
                let done = self.lbl();
                self.term(format!("br i1 {condition}, label %{yes}, label %{no}"));
                self.block(&yes);
                let bits = self.temp();
                if op == TextOp::ListTryGet {
                    self.line(format!(
                        "{bits} = call i64 @tern_list_typed_get({base}, i64 {})",
                        values[1].r
                    ));
                } else {
                    self.line(format!("{bits} = call i64 @tern_list_typed_pop({base})"))
                }
                let value = self.list_decode(k, bits);
                let tag = self.temp();
                let some = self.temp();
                self.line(format!(
                    "{tag} = insertvalue {} zeroinitializer, i1 true, 0",
                    irty(t)
                ));
                self.line(format!(
                    "{some} = insertvalue {} {tag}, {} {}, 1",
                    irty(t),
                    irty(value.t),
                    value.r
                ));
                self.jump(&done);
                self.block(&no);
                self.jump(&done);
                self.block(&done);
                let r = self.temp();
                self.line(format!(
                    "{r} = phi {} [ {some}, %{yes} ], [ zeroinitializer, %{no} ]",
                    irty(t)
                ));
                Val { t, r }
            }
            TextOp::ListGet | TextOp::ListPop => {
                let bits = self.temp();
                if op == TextOp::ListGet {
                    self.line(format!(
                        "{bits} = call i64 @tern_list_typed_get({base}, i64 {})",
                        values[1].r
                    ))
                } else {
                    self.line(format!("{bits} = call i64 @tern_list_typed_pop({base})"))
                }
                self.list_decode(k, bits)
            }
            TextOp::ListClone | TextOp::ListLen => {
                let r = self.temp();
                let name = if op == TextOp::ListClone {
                    "clone"
                } else {
                    "len"
                };
                self.line(format!("{r} = call i64 @tern_list_typed_{name}({base})"));
                Val { t, r }
            }
            TextOp::ListPush | TextOp::ListSet | TextOp::ListClear => {
                match op {
                    TextOp::ListPush => {
                        let word = self.list_bits(&values[1]);
                        self.line(format!(
                            "call void @tern_list_typed_push({base}, i64 {word})"
                        ))
                    }
                    TextOp::ListSet => {
                        let word = self.list_bits(&values[2]);
                        self.line(format!(
                            "call void @tern_list_typed_set({base}, i64 {}, i64 {word})",
                            values[1].r
                        ))
                    }
                    _ => self.line(format!("call void @tern_list_typed_clear({base})")),
                }
                Val {
                    t,
                    r: String::new(),
                }
            }
            _ => unreachable!("unexpected list op"),
        }
    }
    fn lbl(&mut self) -> String {
        self.seq += 1;
        format!("b{}", self.seq)
    }
    fn line(&mut self, s: impl AsRef<str>) {
        self.body.push_str("  ");
        self.body.push_str(s.as_ref());
        self.body.push('\n');
    }
    fn term(&mut self, s: impl AsRef<str>) {
        self.line(s);
        self.ended = true;
    }
    fn block(&mut self, l: &str) {
        self.body.push_str(&format!("{l}:\n"));
        self.label = l.into();
        self.ended = false;
    }
    fn jump(&mut self, l: &str) {
        self.term(format!("br label %{l}"));
    }
    /// Each task loop head is also an entry-switch destination. The runtime
    /// owns the resume index and enforces the deadline and step budget.
    fn loop_head(&mut self) -> (String, Option<usize>) {
        if self.frame_slots.is_some() {
            self.task_state += 1;
            (format!("state{}", self.task_state), Some(self.task_state))
        } else {
            (self.lbl(), None)
        }
    }
    fn loop_backedge(&mut self, head: &str, resume: Option<usize>) {
        if let Some(state) = resume {
            self.line(format!("store i64 {state}, ptr %frame"));
            // Existing scheduler action sleep(0): return to the group between
            // every continuing iteration, even without an explicit await.
            self.term("ret i64 0");
        } else {
            self.jump(head);
        }
    }
    fn temp_slot(&mut self, t: Ty) -> Slot {
        let words = if t.is_aggregate() || matches!(t, Ty::OwnerRecord(_)) {
            self.m.layout_words.get(&t).copied().unwrap_or(match t {
                Ty::Array(ValueItem::Scalar(_), n) => n,
                _ => MAX_FRAME_WORDS + 1,
            })
        } else if t == Ty::Response {
            4
        } else if t.tagged_heap_variant() {
            t.affine_shape()
                .expect("validated affine stack type")
                .stack_words() as usize
        } else {
            1
        };
        self.alloc_words = self.alloc_words.saturating_add(words.max(1));
        let p = self.temp();
        self.alloc
            .push_str(&format!("  {p} = alloca {}\n", irty(t)));
        Slot { t, p }
    }
    fn check_frame(&self, s: Span) -> Res<()> {
        if self.alloc_words > MAX_FRAME_WORDS {
            return Err(crate::Error::at(
                "TERN-E0260",
                s,
                "explicit stack slot allocation exceeds conservative 256 KiB per-function budget",
            ));
        }
        Ok(())
    }
    fn frame_slot(&mut self, t: Ty) -> Slot {
        debug_assert!(t.is_copy_value() || matches!(t, Ty::Text | Ty::List(_)));
        let words = if t.is_aggregate() {
            self.m.layout_words[&t].max(1)
        } else {
            1
        };
        let p = self.temp();
        let slot = self.frame_slots.as_mut().expect("validated task frame");
        let offset = *slot * 8;
        if t.heap_owner() {
            self.frame_owners.push((offset, t));
        }
        *slot += words;
        self.alloc.push_str(&format!(
            "  {p} = getelementptr i8, ptr %frame, i64 {offset}\n"
        ));
        Slot { t, p }
    }
    fn slot(&mut self, n: &str, t: Ty) -> Slot {
        let sl = if self.frame_slots.is_some()
            && (self.scopes.len() == 1 || self.persistent_depth == Some(self.scopes.len()))
        {
            self.frame_slot(t)
        } else {
            self.temp_slot(t)
        };
        self.scopes.last_mut().unwrap().insert(n.into(), sl.clone());
        sl
    }
    fn array_ptr(&mut self, s: &Slot, idx: Val) -> Slot {
        let Ty::Array(t, n) = s.t else { unreachable!() };
        let i = self.temp();
        self.line(format!(
            "{i} = call i64 @tern_check_bounds(i64 {}, i64 {n})",
            idx.r
        ));
        let p = self.temp();
        self.line(format!(
            "{p} = getelementptr inbounds {}, ptr {}, i64 0, i64 {i}",
            irty(s.t),
            s.p
        ));
        Slot { t: t.ty(), p }
    }
    fn field_index(&self, t: Ty, field: &str) -> usize {
        let (Ty::Record(i) | Ty::OwnerRecord(i)) = t else {
            unreachable!()
        };
        self.m.records[&i]
            .fields
            .iter()
            .position(|(n, _)| n == field)
            .unwrap()
    }
    fn field_ptr(&mut self, s: &Slot, field: &str) -> Slot {
        let index = self.field_index(s.t, field);
        let Ty::Record(id) = s.t else { unreachable!() };
        let t = self.m.records[&id].fields[index].1;
        let p = self.temp();
        self.line(format!(
            "{p} = getelementptr inbounds {}, ptr {}, i32 0, i32 {index}",
            irty(s.t),
            s.p
        ));
        Slot { t, p }
    }
    fn get(&self, n: &str) -> Slot {
        self.scopes
            .iter()
            .rev()
            .find_map(|x| x.get(n))
            .unwrap()
            .clone()
    }
    fn load(&mut self, s: Slot) -> Val {
        let r = self.temp();
        self.line(format!("{r} = load {}, ptr {}", irty(s.t), s.p));
        Val { t: s.t, r }
    }
    fn store(&mut self, s: &Slot, v: Val) {
        self.line(format!("store {} {}, ptr {}", irty(s.t), v.r, s.p));
    }
    fn calc(&mut self, op: &str, a: Val, b: Val) -> Val {
        let r = self.temp();
        let t = a.t;
        match (t, op) {
            (Ty::Int, "+" | "-" | "*" | "/" | "%") => {
                let f = match op {
                    "+" => "add",
                    "-" => "sub",
                    "*" => "mul",
                    "/" => "div",
                    _ => "rem",
                };
                self.line(format!(
                    "{r} = call i64 @tern_checked_{f}(i64 {}, i64 {})",
                    a.r, b.r
                ));
                Val { t, r }
            }
            (Ty::Float, "+" | "-" | "*" | "/") => {
                let f = match op {
                    "+" => "fadd",
                    "-" => "fsub",
                    "*" => "fmul",
                    _ => "fdiv",
                };
                self.line(format!("{r} = {f} double {}, {}", a.r, b.r));
                Val { t, r }
            }
            (Ty::String, "==" | "!=") => {
                let p = self.temp();
                let f = if self.m.wasm { "tern_strcmp" } else { "strcmp" };
                self.line(format!("{p} = call i32 @{f}(ptr {}, ptr {})", a.r, b.r));
                let pred = if op == "==" { "eq" } else { "ne" };
                self.line(format!("{r} = icmp {pred} i32 {p}, 0"));
                Val { t: Ty::Bool, r }
            }
            (Ty::Float, _) => {
                let pred = match op {
                    "==" => "oeq",
                    "!=" => "une",
                    "<" => "olt",
                    "<=" => "ole",
                    ">" => "ogt",
                    ">=" => "oge",
                    _ => unreachable!(),
                };
                self.line(format!("{r} = fcmp {pred} double {}, {}", a.r, b.r));
                Val { t: Ty::Bool, r }
            }
            _ => {
                let pred = match op {
                    "==" => "eq",
                    "!=" => "ne",
                    "<" => "slt",
                    "<=" => "sle",
                    ">" => "sgt",
                    ">=" => "sge",
                    _ => unreachable!(),
                };
                self.line(format!("{r} = icmp {pred} {} {}, {}", irty(t), a.r, b.r));
                Val { t: Ty::Bool, r }
            }
        }
    }
    fn write_val(&mut self, v: Val) {
        if self.m.wasm {
            let (f, arg) = match v.t {
                Ty::Int => ("tern_print_i64", format!("i64 {}", v.r)),
                Ty::Float => ("tern_print_f64", format!("double {}", v.r)),
                Ty::String => ("tern_print_str", format!("ptr {}", v.r)),
                Ty::Bool => {
                    let r = self.temp();
                    self.line(format!("{r} = zext i1 {} to i32", v.r));
                    ("tern_print_bool", format!("i32 {r}"))
                }
                Ty::Unit
                | Ty::Array(..)
                | Ty::Record(..)
                | Ty::OwnerRecord(..)
                | Ty::Option(..)
                | Ty::Result(..)
                | Ty::Owned(..)
                | Ty::Loan(..)
                | Ty::Text
                | Ty::HeapOption(_)
                | Ty::HeapResult(..)
                | Ty::TextLoan(..)
                | Ty::List(_)
                | Ty::ListLoan(..)
                | Ty::Response => {
                    unreachable!()
                }
            };
            self.line(format!("call void @{f}({arg})"));
            return;
        }
        if self.m.windows && v.t == Ty::String {
            self.line(format!("call void @tern_win_print_cstr(ptr {})", v.r));
            return;
        }
        let (fmt, arg) = match v.t {
            Ty::Int => ("%lld", format!("i64 {}", v.r)),
            Ty::Float => ("%.17g", format!("double {}", v.r)),
            Ty::String => ("%s", format!("ptr {}", v.r)),
            Ty::Bool => {
                let yes = self.m.string("true");
                let no = self.m.string("false");
                let r = self.temp();
                self.line(format!("{r} = select i1 {}, ptr {yes}, ptr {no}", v.r));
                ("%s", format!("ptr {r}"))
            }
            Ty::Unit
            | Ty::Array(..)
            | Ty::Record(..)
            | Ty::OwnerRecord(..)
            | Ty::Option(..)
            | Ty::Result(..)
            | Ty::Owned(..)
            | Ty::Loan(..)
            | Ty::Text
            | Ty::HeapOption(_)
            | Ty::HeapResult(..)
            | Ty::TextLoan(..)
            | Ty::List(_)
            | Ty::ListLoan(..)
            | Ty::Response => {
                unreachable!()
            }
        };
        let s = self.m.string(fmt);
        self.line(format!("call i32 (ptr, ...) @printf(ptr {s}, {arg})"));
    }
    // JSON values are serialized by typed instructions into a runtime-owned,
    // bounded sink. No language-visible writer/request pointer is created.
    fn json_token(&mut self, token: u8) {
        self.line(format!(
            "call void @tern_json_token(ptr %sink, i32 {token})"
        ));
    }
    fn json_str(&mut self, ptr: &str) {
        self.line(format!("call void @tern_json_string(ptr %sink, ptr {ptr})"));
    }
    fn json_extract(&mut self, v: &Val, i: usize, t: Ty) -> Val {
        let r = self.temp();
        self.line(format!("{r} = extractvalue {} {}, {i}", irty(v.t), v.r));
        Val { t, r }
    }
    fn json_value(&mut self, v: Val) {
        match v.t {
            Ty::Int => self.line(format!("call void @tern_json_int(ptr %sink, i64 {})", v.r)),
            Ty::Float => self.line(format!(
                "call void @tern_json_float(ptr %sink, double {})",
                v.r
            )),
            Ty::Bool => {
                let r = self.temp();
                self.line(format!("{r} = zext i1 {} to i32", v.r));
                self.line(format!("call void @tern_json_bool(ptr %sink, i32 {r})"));
            }
            Ty::String => self.json_str(&v.r),
            Ty::Array(t, n) => {
                self.json_token(b'[');
                for i in 0..n {
                    if i != 0 {
                        self.json_token(b',');
                    }
                    let value = self.json_extract(&v, i, t.ty());
                    self.json_value(value);
                }
                self.json_token(b']');
            }
            Ty::Record(id) => {
                let fields = self.m.records[&id].fields.clone();
                self.json_token(b'{');
                for (i, (n, t)) in fields.iter().enumerate() {
                    if i != 0 {
                        self.json_token(b',');
                    }
                    let key = self.m.string(n);
                    self.json_str(&key);
                    self.json_token(b':');
                    let value = self.json_extract(&v, i, *t);
                    self.json_value(value);
                }
                self.json_token(b'}');
            }
            Ty::Option(t) => {
                let tag = self.json_extract(&v, 0, Ty::Bool);
                let yes = self.lbl();
                let no = self.lbl();
                let end = self.lbl();
                self.term(format!("br i1 {}, label %{yes}, label %{no}", tag.r));
                self.block(&yes);
                let x = self.json_extract(&v, 1, t.ty());
                self.json_value(x);
                self.jump(&end);
                self.block(&no);
                self.json_token(0);
                self.jump(&end);
                self.block(&end);
            }
            Ty::Result(a, b) => {
                let tag = self.json_extract(&v, 0, Ty::Bool);
                let yes = self.lbl();
                let no = self.lbl();
                let end = self.lbl();
                self.term(format!("br i1 {}, label %{yes}, label %{no}", tag.r));
                for (label, key, index, t) in [(&yes, "ok", 1, a), (&no, "err", 2, b)] {
                    self.block(label);
                    self.json_token(b'{');
                    let key = self.m.string(key);
                    self.json_str(&key);
                    self.json_token(b':');
                    let x = self.json_extract(&v, index, t.ty());
                    self.json_value(x);
                    self.json_token(b'}');
                    self.jump(&end);
                }
                self.block(&end);
            }
            _ => unreachable!("unsupported checked JSON type"),
        }
    }
    // Numeric wire order agrees with layout words: declaration order, each
    // array element, Option tag+payload, Result tag+ok+err. The runtime fills
    // inactive payloads with zero; no pointer-bearing type is permitted.
    fn wire_children(&self, t: Ty) -> Vec<Ty> {
        match t {
            Ty::Record(id) => self.m.records[&id].fields.iter().map(|(_, t)| *t).collect(),
            Ty::Array(t, n) => vec![t.ty(); n],
            Ty::Option(t) => vec![Ty::Bool, t.ty()],
            Ty::Result(a, b) => vec![Ty::Bool, a.ty(), b.ty()],
            _ => unreachable!("checked aggregate wire type"),
        }
    }
    fn wire_read(&mut self, t: Ty, index: &mut usize, wasm: bool) -> Val {
        if matches!(t, Ty::Int | Ty::Float | Ty::Bool) {
            let raw = self.temp();
            if wasm {
                self.line(format!(
                    "{raw} = call i64 @tern_api_get_word(i32 %token, i32 {})",
                    *index
                ));
            } else {
                let p = self.temp();
                self.line(format!(
                    "{p} = getelementptr i64, ptr %fields, i64 {}",
                    *index
                ));
                self.line(format!("{raw} = load i64, ptr {p}"));
            }
            *index += 1;
            if t == Ty::Int {
                return Val { t, r: raw };
            }
            let r = self.temp();
            self.line(format!(
                "{r} = {} i64 {raw} to {}",
                if t == Ty::Bool { "trunc" } else { "bitcast" },
                irty(t)
            ));
            return Val { t, r };
        }
        let mut r = "zeroinitializer".to_owned();
        for (i, child) in self.wire_children(t).into_iter().enumerate() {
            let v = self.wire_read(child, index, wasm);
            let next = self.temp();
            self.line(format!(
                "{next} = insertvalue {} {r}, {} {}, {i}",
                irty(t),
                irty(v.t),
                v.r
            ));
            r = next;
        }
        Val { t, r }
    }
    fn wire_pack(&mut self, v: Val, words: &mut Vec<String>) {
        match v.t {
            Ty::Int => words.push(v.r),
            Ty::Float | Ty::Bool => {
                let r = self.temp();
                self.line(format!(
                    "{r} = {} {} {} to i64",
                    if v.t == Ty::Bool { "zext" } else { "bitcast" },
                    irty(v.t),
                    v.r
                ));
                words.push(r)
            }
            t => {
                for (i, child) in self.wire_children(t).into_iter().enumerate() {
                    let x = self.json_extract(&v, i, child);
                    self.wire_pack(x, words);
                }
            }
        }
    }
    fn json_adapter(&mut self, c: &crate::contracts::Contract) -> String {
        let key = format!(
            "typed:{}:{}:{}:{}",
            c.site.text, c.site.post, c.site.principal, c.site.handler
        );
        if let Some(adapter) = self.m.api_adapters.get(&key) {
            return adapter.clone();
        }
        let adapter = format!("@tern_typed_adapter_{}", self.m.api_adapters.len());
        let principal_setup = if c.site.principal {
            "  %principal = call i64 @tern_http_principal()\n"
        } else {
            ""
        };
        let principal_arg = if c.site.principal {
            "i64 %principal, "
        } else {
            ""
        };
        if c.site.text {
            let pre = if c.site.post {
                "  %text = call i64 @tern_text_from_bytes(ptr %bytes, i64 %len)\n"
            } else {
                ""
            };
            let arg = if c.site.post { ", i64 %text" } else { "" };
            let ir = format!("define internal void {adapter}(ptr %sink, i64 %id, ptr %bytes, i64 %len) {{\nentry:\n{principal_setup}{pre}  %out = call i64 {}({principal_arg}i64 %id{arg})\n  call void @tern_text_emit(i64 %out, ptr %sink, ptr @tern_json_utf8)\n  call void @tern_text_drop(i64 %out)\n  ret void\n}}\n", name(&c.site.handler));
            self.m.funcs.push(ir);
            self.m.api_adapters.insert(key, adapter.clone());
            return adapter;
        }
        let mut b = Builder::new(self.m, self.a, self.text_plan);
        let mut params = format!("{principal_arg}i64 %id");
        if c.site.principal {
            b.line("%principal = call i64 @tern_http_principal()");
        }
        if let Some(record) = &c.request {
            let t = Ty::Record(record.id);
            let mut index = 0;
            let value = b.wire_read(t, &mut index, false);
            params.push_str(&format!(", {} {}", irty(t), value.r));
        }
        let r = b.temp();
        b.line(format!(
            "{r} = call {} {}({params})",
            irty(c.response),
            name(&c.site.handler)
        ));
        b.json_value(Val { t: c.response, r });
        b.term("ret void");
        let ir=format!("define internal void {adapter}(ptr %sink, i64 %id, ptr %fields) {{\nentry:\n{}{}\n}}\n",b.alloc,b.body);
        self.m.funcs.push(ir);
        self.m.api_adapters.insert(key, adapter.clone());
        adapter
    }
    fn expr(&mut self, e: &Expr) -> Res<Val> {
        let t = self.a.expr[e.id];
        let val = match &e.kind {
            ExprKind::Int(x) => Val {
                t,
                r: x.to_string(),
            },
            ExprKind::Float(x) => Val {
                t,
                r: format!("0x{:016X}", x.to_bits()),
            },
            ExprKind::Bool(x) => Val {
                t,
                r: x.to_string(),
            },
            ExprKind::Str(x) => Val {
                t,
                r: self.m.string(x),
            },
            ExprKind::Name(n) => self.load(self.get(n)),
            ExprKind::Array(es) => {
                let mut old = "zeroinitializer".to_string();
                for (i, e) in es.iter().enumerate() {
                    let a = self.expr(e)?;
                    let r = self.temp();
                    self.line(format!(
                        "{r} = insertvalue {} {old}, {} {}, {i}",
                        irty(t),
                        irty(a.t),
                        a.r
                    ));
                    old = r;
                }
                Val { t, r: old }
            }
            ExprKind::Index(a, i) => {
                let a = self.expr(a)?;
                let i = self.expr(i)?;
                if a.t.list_item().is_some() {
                    debug_assert_eq!(self.text_plan.0[&e.id].op, TextOp::ListGet);
                    self.lower_list(TextOp::ListGet, t, vec![a, i])
                } else {
                    let slot = self.temp_slot(a.t);
                    self.store(&slot, a);
                    let p = self.array_ptr(&slot, i);
                    self.load(p)
                }
            }
            ExprKind::Record(_, fields) => {
                let mut old = "zeroinitializer".into();
                for (f, e) in fields {
                    let a = self.expr(e)?;
                    let i = self.field_index(t, f);
                    let r = self.temp();
                    self.line(format!(
                        "{r} = insertvalue {} {old}, {} {}, {i}",
                        irty(t),
                        irty(a.t),
                        a.r
                    ));
                    old = r;
                }
                Val { t, r: old }
            }
            ExprKind::Field(a, f) => {
                let a = self.expr(a)?;
                let i = self.field_index(a.t, f);
                let r = self.temp();
                self.line(format!("{r} = extractvalue {} {}, {i}", irty(a.t), a.r));
                Val { t, r }
            }
            ExprKind::Call(_, _) => return self.expr_call(e, t),
            ExprKind::Unary(op, a) => {
                let a = self.expr(a)?;
                let r = self.temp();
                match (t, op.as_str()) {
                    (Ty::Bool, "!") => self.line(format!("{r} = xor i1 {}, true", a.r)),
                    (Ty::Int, "-") => self.line(format!(
                        "{r} = call i64 @tern_checked_sub(i64 0, i64 {})",
                        a.r
                    )),
                    (Ty::Float, "-") => self.line(format!("{r} = fneg double {}", a.r)),
                    _ => unreachable!(),
                };
                Val { t, r }
            }
            ExprKind::Binary(op, a, b) if op == "&&" || op == "||" => {
                let a = self.expr(a)?;
                let from = self.label.clone();
                let rhs = self.lbl();
                let done = self.lbl();
                if op == "&&" {
                    self.term(format!("br i1 {}, label %{rhs}, label %{done}", a.r));
                } else {
                    self.term(format!("br i1 {}, label %{done}, label %{rhs}", a.r));
                }
                self.block(&rhs);
                let b = self.expr(b)?;
                let from_b = self.label.clone();
                self.jump(&done);
                self.block(&done);
                let r = self.temp();
                let constant = if op == "&&" { "false" } else { "true" };
                self.line(format!(
                    "{r} = phi i1 [{constant}, %{from}], [{}, %{from_b}]",
                    b.r
                ));
                Val { t, r }
            }
            ExprKind::Binary(op, a, b) => {
                let a = self.expr(a)?;
                let b = self.expr(b)?;
                self.calc(op, a, b)
            }
        };
        Ok(val)
    }
    // Scalar/aggregate recursion must not reserve the large intrinsic-call
    // lowering frame at every node.
    #[inline(never)]
    fn expr_call(&mut self, e: &Expr, t: Ty) -> Res<Val> {
        match &e.kind {
            ExprKind::Call(n, args) if crate::async_check::group_shape(n).is_some() => {
                self.lower_call_task_group(e, t, n, args)
            }
            ExprKind::Call(n, args) if n == "assert" => self.lower_call_assert(e, t, n, args),
            ExprKind::Call(_, args) if self.text_plan.0.contains_key(&e.id) => {
                self.lower_call_resource(e, t, "", args)
            }
            ExprKind::Call(n, args) if ["own", "move", "read", "write"].contains(&n.as_str()) => {
                self.lower_call_stack_owner(e, t, n, args)
            }
            ExprKind::Call(n, args) if ["Some", "None", "Ok", "Err"].contains(&n.as_str()) => {
                self.lower_call_sum(e, t, n, args)
            }
            ExprKind::Call(n, args) if n == "std.db.transaction" => {
                self.lower_call_transaction(e, t, n, args)
            }
            ExprKind::Call(n, args) if n.starts_with("std.db.") => {
                self.lower_call_db(e, t, n, args)
            }
            ExprKind::Call(n, args)
                if [
                    "std.http.response",
                    "std.http.json",
                    "std.http.json_int",
                    "std.http.json_object_int",
                ]
                .contains(&n.as_str()) =>
            {
                self.lower_call_http_response(e, t, n, args)
            }
            ExprKind::Call(n, args)
                if matches!(
                    n.as_str(),
                    "std.http.serve_routes"
                        | "std.http.serve_routes_auth"
                        | "std.http.serve_routes_tls"
                        | "std.http.serve_routes_tls_auth"
                        | "std.http.serve_routes_tls_users"
                ) =>
            {
                self.lower_call_http_routes(e, t, n, args)
            }
            ExprKind::Call(n, args)
                if [
                    "std.http.serve_json",
                    "std.http.serve_json_post",
                    "std.http.serve_json_text",
                    "std.http.serve_json_text_post",
                ]
                .contains(&n.as_str()) =>
            {
                self.lower_call_http_json(e, t, n, args)
            }
            ExprKind::Call(n, args) if n == "std.http.serve_api" => {
                self.lower_call_http_api(e, t, n, args)
            }
            ExprKind::Call(n, args) if n == "std.http.serve_route" => {
                self.lower_call_http_route(e, t, n, args)
            }
            ExprKind::Call(n, args) if n == "std.http.serve" => {
                self.lower_call_http_legacy(e, t, n, args)
            }
            ExprKind::Call(n, args) if n.starts_with("std.api.") => {
                self.lower_call_client_api(e, t, n, args)
            }
            ExprKind::Call(n, args) if n.starts_with("std.ui.") => {
                self.lower_call_ui(e, t, n, args)
            }
            ExprKind::Call(n, args) if n.starts_with("std.math.") => {
                self.lower_call_math(e, t, n, args)
            }
            ExprKind::Call(n, args) if n == "len" => self.lower_call_len(e, t, n, args),
            ExprKind::Call(n, args) if n == "print" => self.lower_call_print(e, t, n, args),
            ExprKind::Call(n, args) => self.lower_call_user(e, t, n, args),
            _ => unreachable!(),
        }
    }
    #[inline(never)]
    fn lower_call_task_group(&mut self, _e: &Expr, t: Ty, n: &str, args: &[Expr]) -> Res<Val> {
        Ok({
            let (begin, stride) = crate::async_check::group_shape(n).unwrap();
            let deadline = if begin == 1 {
                self.expr(&args[0])?.r
            } else {
                "60000".into()
            };
            let owning =
                args.iter().skip(begin).step_by(stride).any(
                    |e| matches!(&e.kind, ExprKind::Name(f) if self.m.task_cleanup.contains(f)),
                );
            if owning {
                return self.lower_owned_task_group(t, args, begin, stride, deadline);
            }
            if stride == 2 {
                let len = (args.len() - begin) / stride;
                // The fixed array is allocated once at the caller entry, even
                // when the group site executes repeatedly in a sync loop.
                let desc = self.temp();
                self.alloc_words = self.alloc_words.saturating_add(3 * len);
                self.alloc.push_str(&format!(
                    "  {desc} = alloca [{len} x {{ ptr, i64, i64 }}], align 8\n"
                ));
                for (i, item) in args[begin..].chunks_exact(2).enumerate() {
                    let ExprKind::Name(f) = &item[0].kind else {
                        unreachable!()
                    };
                    let context = self.expr(&item[1])?;
                    let row = self.temp();
                    self.line(format!("{row} = getelementptr inbounds [{len} x {{ ptr, i64, i64 }}], ptr {desc}, i64 0, i64 {i}"));
                    let callback = name(f);
                    let slots = self.m.task_slots[f];
                    self.line(format!("store {{ ptr, i64, i64 }} {{ ptr {callback}, i64 {slots}, i64 0 }}, ptr {row}, align 8"));
                    let field = self.temp();
                    self.line(format!("{field} = getelementptr inbounds {{ ptr, i64, i64 }}, ptr {row}, i32 0, i32 2"));
                    self.line(format!("store i64 {}, ptr {field}, align 8", context.r));
                }
                let r = self.temp();
                self.line(format!(
                    "{r} = call i64 @tern_task_run_int(ptr {desc}, i64 {len}, i64 {deadline})"
                ));
                return Ok(Val { t, r });
            }
            let tasks = args
                .iter()
                .skip(begin)
                .map(|e| {
                    let ExprKind::Name(f) = &e.kind else {
                        unreachable!()
                    };
                    format!(
                        "{{ ptr, i64 }} {{ ptr {}, i64 {} }}",
                        name(f),
                        self.m.task_slots[f]
                    )
                })
                .collect::<Vec<_>>();
            let len = tasks.len();
            let label = format!("@.tern_task_specs{}", self.m.globals.len());
            self.m.globals.push(format!(
                "{label} = private constant [{len} x {{ ptr, i64 }}] [{}], align 8",
                tasks.join(", ")
            ));
            let r = self.temp();
            self.line(format!(
                "{r} = call i64 @tern_task_run(ptr {label}, i64 {len}, i64 {deadline})"
            ));
            Val { t, r }
        })
    }
    // Keep original task descriptor ABI and IR for groups with no
    // persistent heap owner. New descriptors include a cleanup pointer.
    fn lower_owned_task_group(
        &mut self,
        t: Ty,
        args: &[Expr],
        begin: usize,
        stride: usize,
        deadline: String,
    ) -> Res<Val> {
        let len = (args.len() - begin) / stride;
        if stride == 2 {
            let desc = self.temp();
            self.alloc_words = self.alloc_words.saturating_add(4 * len);
            self.alloc.push_str(&format!(
                "  {desc} = alloca [{len} x {{ ptr, ptr, i64, i64 }}], align 8\n"
            ));
            for (i, item) in args[begin..].chunks_exact(2).enumerate() {
                let ExprKind::Name(f) = &item[0].kind else {
                    unreachable!()
                };
                let context = self.expr(&item[1])?;
                let row = self.temp();
                self.line(format!("{row} = getelementptr inbounds [{len} x {{ ptr, ptr, i64, i64 }}], ptr {desc}, i64 0, i64 {i}"));
                let cb = name(f);
                let cleanup = if self.m.task_cleanup.contains(f) {
                    format!("{cb}_cleanup")
                } else {
                    "null".into()
                };
                let slots = self.m.task_slots[f];
                self.line(format!("store {{ ptr, ptr, i64, i64 }} {{ ptr {cb}, ptr {cleanup}, i64 {slots}, i64 0 }}, ptr {row}, align 8"));
                let field = self.temp();
                self.line(format!("{field} = getelementptr inbounds {{ ptr, ptr, i64, i64 }}, ptr {row}, i32 0, i32 3"));
                self.line(format!("store i64 {}, ptr {field}, align 8", context.r));
            }
            let r = self.temp();
            self.line(format!(
                "{r} = call i64 @tern_task_run_owned_int(ptr {desc}, i64 {len}, i64 {deadline})"
            ));
            return Ok(Val { t, r });
        }
        let tasks = args
            .iter()
            .skip(begin)
            .map(|e| {
                let ExprKind::Name(f) = &e.kind else {
                    unreachable!()
                };
                let cb = name(f);
                let cleanup = if self.m.task_cleanup.contains(f) {
                    format!("{cb}_cleanup")
                } else {
                    "null".into()
                };
                format!(
                    "{{ ptr, ptr, i64 }} {{ ptr {cb}, ptr {cleanup}, i64 {} }}",
                    self.m.task_slots[f]
                )
            })
            .collect::<Vec<_>>();
        let label = format!("@.tern_task_specs{}", self.m.globals.len());
        self.m.globals.push(format!(
            "{label} = private constant [{len} x {{ ptr, ptr, i64 }}] [{}], align 8",
            tasks.join(", ")
        ));
        let r = self.temp();
        self.line(format!(
            "{r} = call i64 @tern_task_run_owned(ptr {label}, i64 {len}, i64 {deadline})"
        ));
        Ok(Val { t, r })
    }
    #[inline(never)]
    fn lower_call_assert(&mut self, _e: &Expr, t: Ty, _n: &str, args: &[Expr]) -> Res<Val> {
        Ok({
            let a = self.expr(&args[0])?;
            self.line(format!("call void @tern_assert(i1 {})", a.r));
            Val {
                t,
                r: String::new(),
            }
        })
    }
    #[inline(never)]
    fn lower_call_resource(&mut self, e: &Expr, t: Ty, _n: &str, args: &[Expr]) -> Res<Val> {
        Ok({
            let instruction = &self.text_plan.0[&e.id];
            let symbol = instruction.op.symbol();
            if matches!(instruction.op, TextOp::Move | TextOp::ListMove) {
                let ExprKind::Name(owner) = &args[0].kind else {
                    unreachable!()
                };
                let slot = self.get(owner);
                let value = self.load(slot.clone());
                self.store(
                    &slot,
                    Val {
                        t: slot.t,
                        r: "0".into(),
                    },
                );
                return Ok(value);
            }
            debug_assert_eq!(instruction.result, t);
            debug_assert!(args
                .iter()
                .zip(&instruction.operands)
                .all(|(a, (id, ty))| a.id == *id && self.a.expr[a.id] == *ty));
            let op = instruction.op;
            if op.list_op() {
                let mut values = Vec::new();
                for arg in args {
                    values.push(self.expr(arg)?);
                }
                return Ok(self.lower_list(op, t, values));
            }
            if op == TextOp::FromBool {
                // Runtime ABI takes an integer word and independently checks
                // 0/1, rather than exposing Rust bool to forged FFI.
                let arg = self.expr(&args[0])?;
                let word = self.temp();
                self.line(format!("{word} = zext i1 {} to i64", arg.r));
                let r = self.temp();
                self.line(format!("{r} = call i64 @tern_text_from_bool(i64 {word})"));
                return Ok(Val { t, r });
            }
            if matches!(
                op,
                TextOp::ParseInt | TextOp::ParseFloat | TextOp::ParseBool
            ) {
                let arg = self.expr(&args[0])?;
                let tag = self.temp();
                let payload;
                let value_ty;
                if op == TextOp::ParseInt {
                    // Both checks read the same immutable live owner, with
                    // no intervening effect. Invalid input has zero payload.
                    let valid = self.temp();
                    self.line(format!(
                        "{valid} = call i64 @tern_text_parse_int_valid(i64 {})",
                        arg.r
                    ));
                    self.line(format!("{tag} = icmp eq i64 {valid}, 1"));
                    let word = self.temp();
                    self.line(format!(
                        "{word} = call i64 @tern_text_parse_int_value(i64 {})",
                        arg.r
                    ));
                    payload = self.temp();
                    self.line(format!("{payload} = select i1 {tag}, i64 {word}, i64 0"));
                    value_ty = "i64";
                } else if op == TextOp::ParseFloat {
                    let valid = self.temp();
                    self.line(format!(
                        "{valid} = call i64 @tern_text_parse_float_valid(i64 {})",
                        arg.r
                    ));
                    self.line(format!("{tag} = icmp eq i64 {valid}, 1"));
                    let word = self.temp();
                    self.line(format!(
                        "{word} = call double @tern_text_parse_float_value(i64 {})",
                        arg.r
                    ));
                    payload = self.temp();
                    self.line(format!(
                        "{payload} = select i1 {tag}, double {word}, double 0.0"
                    ));
                    value_ty = "double";
                } else {
                    let word = self.temp();
                    self.line(format!(
                        "{word} = call i64 @tern_text_parse_bool_word(i64 {})",
                        arg.r
                    ));
                    self.line(format!("{tag} = icmp ult i64 {word}, 2"));
                    payload = self.temp();
                    self.line(format!("{payload} = icmp eq i64 {word}, 1"));
                    value_ty = "i1";
                }
                let tagged = self.temp();
                let r = self.temp();
                self.line(format!(
                    "{tagged} = insertvalue {} zeroinitializer, i1 {tag}, 0",
                    irty(t)
                ));
                self.line(format!(
                    "{r} = insertvalue {} {tagged}, {value_ty} {payload}, 1",
                    irty(t)
                ));
                return Ok(Val { t, r });
            }
            let mut values = Vec::new();
            for a in args {
                let value = self.expr(a)?;
                values.push(format!("{} {}", irty(value.t), value.r));
            }
            let params = values.join(", ");
            if t == Ty::Unit {
                self.line(format!("call void @{symbol}({params})"));
                Val {
                    t,
                    r: String::new(),
                }
            } else if t == Ty::Bool {
                let x = self.temp();
                self.line(format!("{x} = call i32 @{symbol}({params})"));
                let r = self.temp();
                self.line(format!("{r} = icmp ne i32 {x}, 0"));
                Val { t, r }
            } else {
                let r = self.temp();
                self.line(format!(
                    "{r} = call {} @{symbol}({params})",
                    if t == Ty::Float { "double" } else { "i64" }
                ));
                Val { t, r }
            }
        })
    }
    #[inline(never)]
    fn lower_call_stack_owner(&mut self, _e: &Expr, t: Ty, n: &str, args: &[Expr]) -> Res<Val> {
        Ok({
            if n == "move" && (t.heap_variant() || matches!(t, Ty::OwnerRecord(_))) {
                let ExprKind::Name(owner) = &args[0].kind else {
                    unreachable!()
                };
                let slot = self.get(owner);
                let v = self.load(slot.clone());
                self.store(
                    &slot,
                    Val {
                        t,
                        r: if t.tagged_heap_variant() || matches!(t, Ty::OwnerRecord(_)) {
                            "zeroinitializer"
                        } else {
                            "0"
                        }
                        .into(),
                    },
                );
                v
            } else if n == "own" || n == "move" {
                let a = self.expr(&args[0])?;
                Val { t, r: a.r }
            } else {
                let ExprKind::Name(name) = &args[0].kind else {
                    unreachable!()
                };
                let slot = self.get(name);
                if n == "read" {
                    let a = self.load(slot);
                    Val { t, r: a.r }
                } else {
                    let a = self.expr(&args[1])?;
                    self.store(&slot, a);
                    Val {
                        t,
                        r: String::new(),
                    }
                }
            }
        })
    }
    #[inline(never)]
    fn lower_call_sum(&mut self, _e: &Expr, t: Ty, n: &str, args: &[Expr]) -> Res<Val> {
        Ok({
            if matches!(t, Ty::HeapOption(_)) && !t.tagged_heap_variant() {
                let r = if n == "None" {
                    "0".into()
                } else {
                    self.expr(&args[0])?.r
                };
                Val { t, r }
            } else if n == "None" {
                Val {
                    t,
                    r: "zeroinitializer".into(),
                }
            } else {
                let value = self.expr(&args[0])?;
                let tag = self.temp();
                let r = self.temp();
                let active = n != "Err";
                self.line(format!(
                    "{tag} = insertvalue {} zeroinitializer, i1 {active}, 0",
                    irty(t)
                ));
                self.line(format!(
                    "{r} = insertvalue {} {tag}, {} {}, {}",
                    irty(t),
                    irty(value.t),
                    value.r,
                    if active { 1 } else { 2 }
                ));
                Val { t, r }
            }
        })
    }
    #[inline(never)]
    fn lower_call_transaction(&mut self, _e: &Expr, t: Ty, _n: &str, args: &[Expr]) -> Res<Val> {
        Ok({
            let count = args.len() - 1;
            let ExprKind::Name(handler) = &args[count].kind else {
                unreachable!()
            };
            let mut params = Vec::new();
            for arg in &args[..count] {
                params.push(self.expr(arg)?.r);
            }
            while params.len() < 2 {
                params.push("0".into());
            }
            let key = format!("transaction:{handler}:{count}");
            let adapter = if let Some(name) = self.m.api_adapters.get(&key) {
                name.clone()
            } else {
                let name_ = format!("@tern_transaction_adapter_{}", self.m.api_adapters.len());
                let args = ["i64 %a", "i64 %b"][..count].join(", ");
                let ir=format!("define internal i64 {name_}(i64 %a, i64 %b) {{\nentry:\n  %status = call i64 {}({args})\n  ret i64 %status\n}}\n",name(handler));
                self.m.funcs.push(ir);
                self.m.api_adapters.insert(key, name_.clone());
                name_
            };
            let r = self.temp();
            self.line(format!(
                "{r} = call i64 @tern_db_transaction(ptr {adapter}, i64 {}, i64 {})",
                params[0], params[1]
            ));
            Val { t, r }
        })
    }
    #[inline(never)]
    fn lower_call_db(&mut self, _e: &Expr, t: Ty, n: &str, args: &[Expr]) -> Res<Val> {
        Ok({
            let op = &n[7..];
            let mut vs = Vec::new();
            for arg in args {
                let a = self.expr(arg)?;
                if a.t == Ty::Bool {
                    let z = self.temp();
                    self.line(format!("{z} = zext i1 {} to i64", a.r));
                    vs.push(format!("i64 {z}"));
                } else {
                    vs.push(format!("{} {}", irty(a.t), a.r));
                }
            }
            if matches!(op, "firestore_try_get_int" | "firestore_cloud_try_get_int") {
                let slot = self.temp_slot(Ty::Int);
                self.line(format!("store i64 0, ptr {}", slot.p));
                let status = self.temp();
                self.line(format!(
                    "{status} = call i64 @tern_db_{op}({}, ptr {})",
                    vs.join(", "),
                    slot.p
                ));
                let value = self.temp();
                self.line(format!("{value} = load i64, ptr {}", slot.p));
                let ok = self.temp();
                self.line(format!("{ok} = icmp eq i64 {status}, 0"));
                let tag = self.temp();
                let payload = self.temp();
                let r = self.temp();
                self.line(format!(
                    "{tag} = insertvalue {} zeroinitializer, i1 {ok}, 0",
                    irty(t)
                ));
                self.line(format!(
                    "{payload} = insertvalue {} {tag}, i64 {value}, 1",
                    irty(t)
                ));
                self.line(format!(
                    "{r} = insertvalue {} {payload}, i64 {status}, 2",
                    irty(t)
                ));
                return Ok(Val { t, r });
            }
            let r = self.temp();
            self.line(format!("{r} = call i64 @tern_db_{op}({})", vs.join(", ")));
            if t == Ty::Bool {
                let b = self.temp();
                self.line(format!("{b} = icmp ne i64 {r}, 0"));
                Val { t, r: b }
            } else {
                Val { t, r }
            }
        })
    }
    #[inline(never)]
    fn lower_call_http_response(&mut self, _e: &Expr, t: Ty, n: &str, args: &[Expr]) -> Res<Val> {
        Ok({
            let status = self.expr(&args[0])?;
            let (body, kind, value) = match n {
                "std.http.json_int" => (String::from("null"), 2, self.expr(&args[1])?.r),
                "std.http.json_object_int" => {
                    let key = self.expr(&args[1])?;
                    let val = self.expr(&args[2])?;
                    (key.r, 3, val.r)
                }
                _ => (
                    self.expr(&args[1])?.r,
                    usize::from(n == "std.http.json"),
                    "0".into(),
                ),
            };
            let a = self.temp();
            let b = self.temp();
            let c = self.temp();
            let r = self.temp();
            self.line(format!(
                "{a} = insertvalue {} zeroinitializer, i64 {}, 0",
                irty(t),
                status.r
            ));
            self.line(format!("{b} = insertvalue {} {a}, ptr {body}, 1", irty(t)));
            self.line(format!("{c} = insertvalue {} {b}, i64 {kind}, 2", irty(t)));
            self.line(format!("{r} = insertvalue {} {c}, i64 {value}, 3", irty(t)));
            Val { t, r }
        })
    }
    #[inline(never)]
    fn lower_call_http_routes(&mut self, e: &Expr, t: Ty, n: &str, args: &[Expr]) -> Res<Val> {
        Ok({
            let port = self.expr(&args[0])?;
            let max = self.expr(&args[1])?;
            let ty = "{ ptr, i32, ptr, ptr, ptr }";
            let table = format!("@tern_route_table_{}", e.id);
            let mut entries = Vec::new();
            for route in args[2..].chunks_exact(3) {
                let c = self.a.contracts[&route[1].id].clone();
                let path = self.m.string(&c.site.prefix);
                let adapter = self.json_adapter(&c);
                let mode = if c.site.hydrate {
                    5
                } else if c.site.page {
                    4
                } else {
                    i32::from(c.site.post) + if c.site.text { 2 } else { 0 }
                };
                let schema = if c.site.text {
                    "null".into()
                } else {
                    c.request_wire(&self.m.records.values().cloned().collect::<Vec<_>>())
                        .map(|s| self.m.string(&s))
                        .unwrap_or("null".into())
                };
                let (numeric, text) = if c.site.text {
                    ("null".into(), adapter)
                } else {
                    (adapter, "null".into())
                };
                entries.push(format!(
                    "{ty} {{ ptr {path}, i32 {mode}, ptr {schema}, ptr {numeric}, ptr {text} }}"
                ));
            }
            self.m.globals.push(format!(
                "{table} = private constant [{} x {ty}] [{}]",
                entries.len(),
                entries.join(", ")
            ));
            let r = self.temp();
            let suffix = n.strip_prefix("std.http.serve_routes").unwrap();
            self.line(format!("{r} = call i64 @tern_http_manifest_routes{suffix}(i64 {}, ptr {table}, i64 {}, i64 {})",port.r,entries.len(),max.r));
            Val { t, r }
        })
    }
    #[inline(never)]
    fn lower_call_http_json(&mut self, e: &Expr, t: Ty, _n: &str, args: &[Expr]) -> Res<Val> {
        Ok({
            let port = self.expr(&args[0])?;
            let path = self.expr(&args[1])?;
            let max = self.expr(&args[3])?;
            let c = self.a.contracts[&e.id].clone();
            if c.site.text {
                let adapter = self.json_adapter(&c);
                let r = self.temp();
                self.line(format!("{r} = call i64 @tern_http_manifest_text(i64 {}, ptr {}, ptr {adapter}, i32 {}, i64 {})", port.r, path.r, i32::from(c.site.post), max.r));
                return Ok(Val { t, r });
            }
            let schema = c
                .request_wire(&self.m.records.values().cloned().collect::<Vec<_>>())
                .map(|s| self.m.string(&s))
                .unwrap_or("null".into());
            let adapter = self.json_adapter(&c);
            let r = self.temp();
            self.line(format!("{r} = call i64 @tern_http_manifest_typed(i64 {}, ptr {}, ptr {adapter}, ptr {schema}, i64 {})",port.r,path.r,max.r));
            Val { t, r }
        })
    }
    #[inline(never)]
    fn lower_call_http_api(&mut self, _e: &Expr, t: Ty, _n: &str, args: &[Expr]) -> Res<Val> {
        Ok({
            let port = self.expr(&args[0])?;
            let path = self.expr(&args[1])?;
            let ExprKind::Name(f) = &args[2].kind else {
                unreachable!()
            };
            let max = self.expr(&args[3])?;
            let adapter = if let Some(a) = self.m.api_adapters.get(f) {
                a.clone()
            } else {
                let a = format!("@tern_api_adapter_{}", self.m.api_adapters.len());
                let ir=format!("define internal void {a}(ptr %out, i64 %id) {{\nentry:\n  %v = call {{ i64, ptr, i64, i64 }} {}(i64 %id)\n  store {{ i64, ptr, i64, i64 }} %v, ptr %out\n  ret void\n}}\n",name(f));
                self.m.funcs.push(ir);
                self.m.api_adapters.insert(f.clone(), a.clone());
                a
            };
            let r = self.temp();
            self.line(format!(
                "{r} = call i64 @tern_http_manifest_api(i64 {}, ptr {}, ptr {adapter}, i64 {})",
                port.r, path.r, max.r
            ));
            Val { t, r }
        })
    }
    #[inline(never)]
    fn lower_call_http_route(&mut self, _e: &Expr, t: Ty, _n: &str, args: &[Expr]) -> Res<Val> {
        Ok({
            let port = self.expr(&args[0])?;
            let path = self.expr(&args[1])?;
            let ExprKind::Name(f) = &args[2].kind else {
                unreachable!()
            };
            let max = self.expr(&args[3])?;
            let r = self.temp();
            self.line(format!(
                "{r} = call i64 @tern_http_manifest_route(i64 {}, ptr {}, ptr {}, i64 {})",
                port.r,
                path.r,
                name(f),
                max.r
            ));
            Val { t, r }
        })
    }
    #[inline(never)]
    fn lower_call_http_legacy(&mut self, _e: &Expr, t: Ty, _n: &str, args: &[Expr]) -> Res<Val> {
        Ok({
            let p = self.expr(&args[0])?;
            let body = self.expr(&args[1])?;
            let max = self.expr(&args[2])?;
            let r = self.temp();
            self.line(format!(
                "{r} = call i64 @tern_http_manifest_serve(i64 {}, ptr {}, i64 {})",
                p.r, body.r, max.r
            ));
            Val { t, r }
        })
    }
    #[inline(never)]
    fn lower_call_client_api(&mut self, e: &Expr, t: Ty, n: &str, args: &[Expr]) -> Res<Val> {
        Ok({
            let r = if n == "std.api.cancel" {
                let r = self.temp();
                self.line(format!("{r} = call i64 @tern_api_cancel()"));
                r
            } else {
                let site = &self.a.api_sites[&e.id];
                let id = self.expr(&args[1])?;
                if site.site.text {
                    let handle = if site.site.post {
                        self.expr(&args[2])?.r
                    } else {
                        "0".into()
                    };
                    let r = self.temp();
                    self.line(format!(
                        "{r} = call i64 @tern_api_text_start(i32 {}, i64 {}, i64 {handle})",
                        e.id, id.r
                    ));
                    return Ok(Val { t, r });
                }
                let (ptr, count) = if let Some(request) = site.request {
                    let v = self.expr(&args[2])?;
                    debug_assert_eq!(request, v.t);
                    let mut words = Vec::new();
                    self.wire_pack(v, &mut words);
                    let count = words.len();
                    let array = Ty::Array(ValueItem::Scalar(Scalar::Int), count);
                    let mut value = "zeroinitializer".to_owned();
                    for (i, word) in words.iter().enumerate() {
                        let next = self.temp();
                        self.line(format!(
                            "{next} = insertvalue {} {value}, i64 {word}, {i}",
                            irty(array)
                        ));
                        value = next;
                    }
                    let slot = self.temp_slot(array);
                    self.store(&slot, Val { t: array, r: value });
                    (slot.p, count)
                } else {
                    ("null".into(), 0)
                };
                let r = self.temp();
                self.line(format!(
                    "{r} = call i64 @tern_api_start(i32 {}, i64 {}, ptr {ptr}, i32 {count})",
                    e.id, id.r
                ));
                r
            };
            Val { t, r }
        })
    }
    #[inline(never)]
    fn lower_call_ui(&mut self, _e: &Expr, t: Ty, n: &str, args: &[Expr]) -> Res<Val> {
        Ok({
            let op = &n[7..];
            let id = self.expr(&args[0])?;
            if ["get_int", "read_state", "input_int"].contains(&op) {
                let r = self.temp();
                self.line(format!("{r} = call i64 @tern_ui_{op}(ptr {})", id.r));
                Val { t, r }
            } else {
                if op == "on_click" {
                    let ExprKind::Name(f) = &args[1].kind else {
                        unreachable!()
                    };
                    let idx = self.a.events.iter().position(|x| x == f).unwrap();
                    self.line(format!(
                        "call void @tern_ui_on_click(ptr {}, i32 {idx})",
                        id.r
                    ));
                } else if op == "on_click_int" {
                    let context = self.expr(&args[1])?;
                    let ExprKind::Name(f) = &args[2].kind else {
                        unreachable!()
                    };
                    let idx = self.a.int_events.iter().position(|x| x == f).unwrap();
                    self.line(format!(
                        "call void @tern_ui_on_click_int(ptr {}, i32 {idx}, i64 {})",
                        id.r, context.r
                    ));
                } else if op == "enabled" {
                    let v = self.expr(&args[1])?;
                    let r = self.temp();
                    self.line(format!("{r} = zext i1 {} to i32", v.r));
                    self.line(format!("call void @tern_ui_enabled(ptr {}, i32 {r})", id.r));
                } else {
                    let mut values = vec![format!("ptr {}", id.r)];
                    for arg in &args[1..] {
                        let v = self.expr(arg)?;
                        values.push(format!("{} {}", irty(v.t), v.r));
                    }
                    self.line(format!("call void @tern_ui_{op}({})", values.join(", ")));
                }
                Val {
                    t,
                    r: String::new(),
                }
            }
        })
    }
    #[inline(never)]
    fn lower_call_math(&mut self, _e: &Expr, t: Ty, n: &str, args: &[Expr]) -> Res<Val> {
        Ok({
            let op = &n[9..];
            let a = self.expr(&args[0])?;
            if op == "sqrt" {
                let input = if a.t == Ty::Int {
                    let r = self.temp();
                    self.line(format!("{r} = sitofp i64 {} to double", a.r));
                    r
                } else {
                    a.r
                };
                let r = self.temp();
                self.line(format!("{r} = call double @llvm.sqrt.f64(double {input})"));
                Val { t, r }
            } else if op == "abs" {
                let r = self.temp();
                if a.t == Ty::Float {
                    self.line(format!("{r} = call double @llvm.fabs.f64(double {})", a.r));
                } else {
                    self.line(format!("{r} = call i64 @tern_checked_abs(i64 {})", a.r));
                }
                Val { t, r }
            } else {
                let b = self.expr(&args[1])?;
                let cond = self.calc(if op == "min" { "<" } else { ">" }, a.clone(), b.clone());
                let r = self.temp();
                self.line(format!(
                    "{r} = select i1 {}, {} {}, {} {}",
                    cond.r,
                    irty(t),
                    a.r,
                    irty(t),
                    b.r
                ));
                Val { t, r }
            }
        })
    }
    #[inline(never)]
    fn lower_call_len(&mut self, _e: &Expr, t: Ty, _n: &str, args: &[Expr]) -> Res<Val> {
        Ok({
            let a = self.expr(&args[0])?;
            let Ty::Array(_, len) = a.t else {
                unreachable!()
            };
            Val {
                t,
                r: len.to_string(),
            }
        })
    }
    #[inline(never)]
    fn lower_call_print(&mut self, e: &Expr, t: Ty, _n: &str, args: &[Expr]) -> Res<Val> {
        Ok({
            if let ExprKind::Str(s) = &args[0].kind {
                for part in interpolation(s, e.s)? {
                    let v = match part {
                        Part::Text(st) => Val {
                            t: Ty::String,
                            r: self.m.string(&st),
                        },
                        Part::Name(n) => self.load(self.get(&n)),
                    };
                    self.write_val(v);
                }
            } else {
                let v = self.expr(&args[0])?;
                self.write_val(v);
            }
            if self.m.wasm {
                self.line("call void @tern_print_newline()");
            } else {
                self.line("call i32 @putchar(i32 10)");
            }
            Val {
                t,
                r: String::new(),
            }
        })
    }
    #[inline(never)]
    fn lower_call_user(&mut self, _e: &Expr, t: Ty, n: &str, args: &[Expr]) -> Res<Val> {
        Ok({
            let mut values = Vec::new();
            for a in args {
                let v = self.expr(a)?;
                values.push(format!("{} {}", irty(v.t), v.r));
            }
            let f = format!("call {} {}({})", irty(t), name(n), values.join(", "));
            if t == Ty::Unit {
                self.line(f);
                Val {
                    t,
                    r: String::new(),
                }
            } else {
                let r = self.temp();
                self.line(format!("{r} = {f}"));
                Val { t, r }
            }
        })
    }
    // Text slots contain an affine handle, zero after transfer or cleanup.
    fn dispose(&mut self, slot: &Slot) {
        if slot.t.heap_owner() {
            let v = self.load(slot.clone());
            self.drop_heap_handle(slot.t, &v.r);
            self.store(
                slot,
                Val {
                    t: slot.t,
                    r: if slot.t.tagged_heap_variant() || matches!(slot.t, Ty::OwnerRecord(_)) {
                        "zeroinitializer"
                    } else {
                        "0"
                    }
                    .into(),
                },
            );
        }
    }
    fn drop_heap_handle(&mut self, t: Ty, r: &str) {
        if let Ty::OwnerRecord(id) = t {
            let fields = self.m.records[&id].fields.clone();
            for (i, (_, field)) in fields.iter().enumerate().rev() {
                if field.heap_owner() {
                    let handle = self.temp();
                    self.line(format!("{handle} = extractvalue {} {r}, {i}", irty(t)));
                    self.drop_heap_handle(*field, &handle);
                }
            }
            return;
        }
        if let Ty::HeapOption(p @ HeapPayload::Nested(_)) = t {
            let handle = self.temp();
            self.line(format!("{handle} = extractvalue {} {r}, 1", irty(t)));
            self.drop_heap_handle(p.ty(), &handle);
            return;
        }
        if let Ty::HeapResult(a, b) = t {
            for (payload, i) in [(a, 1), (b, 2)] {
                if let Some(owner) = payload.owner() {
                    let handle = self.temp();
                    self.line(format!("{handle} = extractvalue {} {r}, {i}", irty(t)));
                    self.drop_heap_handle(owner.ty(), &handle);
                }
            }
            return;
        }
        let payload = match t {
            Ty::HeapOption(k) => k.ty(),
            _ => t,
        };
        if let Some(k) = payload.list_item() {
            self.line(format!(
                "call void @tern_list_typed_drop(i64 {}, i64 {})",
                list_tag(k),
                r
            ));
        } else {
            self.line(format!("call void @tern_text_drop(i64 {})", r));
        }
    }
    fn drop_scope(&mut self, index: usize) {
        let mut slots: Vec<_> = self.scopes[index]
            .values()
            .filter(|s| s.t.heap_owner())
            .cloned()
            .collect();
        // Stable cleanup order across builds (reverse allocation order).
        slots.sort_by_key(|s| {
            std::cmp::Reverse(s.p.trim_start_matches("%v").parse::<usize>().unwrap())
        });
        for slot in slots {
            self.dispose(&slot);
        }
    }
    fn drop_all(&mut self) {
        for idx in (0..self.scopes.len()).rev() {
            self.drop_scope(idx);
        }
    }
    fn pop_scope(&mut self) {
        if !self.ended {
            self.drop_scope(self.scopes.len() - 1);
        }
        self.scopes.pop();
    }
    fn scoped(&mut self, b: &[Stmt]) -> Res<()> {
        self.scopes.push(HashMap::new());
        let previous = self.persistent_depth;
        self.persistent_depth = if self.frame_slots.is_some() && crate::async_check::has_suspend(b)
        {
            Some(self.scopes.len())
        } else {
            None
        };
        self.stmts(b)?;
        self.pop_scope();
        self.persistent_depth = previous;
        Ok(())
    }
    fn charge_http(&mut self) {
        if self.a.http && !self.m.wasm {
            self.line("call void @tern_http_charge()");
        }
    }
    fn lower_suspend(&mut self, st: &Stmt) -> Res<()> {
        if self.frame_slots.is_none()
            || (self.scopes.len() != 1 && self.persistent_depth != Some(self.scopes.len()))
        {
            return Err(crate::Error::at(
                "TERN-E0220",
                st.s,
                "await requires a persistent async frame scope",
            ));
        }
        let (e, recv) = match &st.kind {
            StmtKind::Await(e) => (e, None),
            StmtKind::AwaitRecv(n, _, _, e) => (e, Some(n)),
            _ => unreachable!("non-suspension statement"),
        };
        let ExprKind::Call(op, args) = &e.kind else {
            unreachable!()
        };
        if op == "std.fs.read_int_for" {
            return self.lower_async_file_int(e, args, recv.expect("validated async file binding"));
        }
        let a = self.expr(&args[0])?;
        let result = if op == "std.task.sleep" {
            let valid = self.temp();
            let result = self.temp();
            self.line(format!("{valid} = icmp ule i64 {}, 60000", a.r));
            self.line(format!("{result} = select i1 {valid}, i64 {}, i64 -2", a.r));
            result
        } else {
            // Scheduler frame header: state, channel number, Int payload.
            let ch = self.temp();
            self.line(format!("{ch} = getelementptr i64, ptr %frame, i64 1"));
            self.line(format!("store i64 {}, ptr {ch}", a.r));
            if op == "std.task.send" {
                let value = self.expr(&args[1])?;
                let payload = self.temp();
                self.line(format!("{payload} = getelementptr i64, ptr %frame, i64 2"));
                self.line(format!("store i64 {}, ptr {payload}", value.r));
                "-3".into()
            } else if op == "std.task.send_for" {
                let value = self.expr(&args[1])?;
                let timeout = self.expr(&args[2])?;
                let payload = self.temp();
                self.line(format!("{payload} = getelementptr i64, ptr %frame, i64 2"));
                self.line(format!("store i64 {}, ptr {payload}", value.r));
                let valid = self.temp();
                let encoded = self.temp();
                let status = self.temp();
                self.line(format!("{valid} = icmp ule i64 {}, 60000", timeout.r));
                self.line(format!("{encoded} = sub i64 -100000, {}", timeout.r));
                self.line(format!(
                    "{status} = select i1 {valid}, i64 {encoded}, i64 -2"
                ));
                status
            } else if op == "std.task.recv_for" {
                let timeout = self.expr(&args[1])?;
                let payload = self.temp();
                self.line(format!("{payload} = getelementptr i64, ptr %frame, i64 2"));
                self.line(format!("store i64 {}, ptr {payload}", timeout.r));
                "-5".into()
            } else {
                "-4".into()
            }
        };
        self.task_state += 1;
        self.line(format!("store i64 {}, ptr %frame", self.task_state));
        self.term(format!("ret i64 {result}"));
        self.block(&format!("state{}", self.task_state));
        if let Some(n) = recv {
            let payload = self.temp();
            self.line(format!("{payload} = getelementptr i64, ptr %frame, i64 2"));
            let r = self.temp();
            self.line(format!("{r} = load i64, ptr {payload}"));
            if op == "std.task.recv_for" {
                let t = self.a.expr[e.id];
                let tag_ptr = self.temp();
                self.line(format!("{tag_ptr} = getelementptr i64, ptr %frame, i64 1"));
                let word = self.temp();
                self.line(format!("{word} = load i64, ptr {tag_ptr}"));
                let tag = self.temp();
                self.line(format!("{tag} = icmp eq i64 {word}, 1"));
                let payload = self.temp();
                self.line(format!("{payload} = select i1 {tag}, i64 {r}, i64 0"));
                let tagged = self.temp();
                self.line(format!(
                    "{tagged} = insertvalue {} zeroinitializer, i1 {tag}, 0",
                    irty(t)
                ));
                let result = self.temp();
                self.line(format!(
                    "{result} = insertvalue {} {tagged}, i64 {payload}, 1",
                    irty(t)
                ));
                let s = self.slot(n, t);
                self.store(&s, Val { t, r: result });
            } else if op == "std.task.send_for" {
                let ptr = self.temp();
                let word = self.temp();
                let tag = self.temp();
                self.line(format!("{ptr} = getelementptr i64, ptr %frame, i64 1"));
                self.line(format!("{word} = load i64, ptr {ptr}"));
                self.line(format!("{tag} = icmp eq i64 {word}, 1"));
                let s = self.slot(n, Ty::Bool);
                self.store(
                    &s,
                    Val {
                        t: Ty::Bool,
                        r: tag,
                    },
                );
            } else {
                let s = self.slot(n, Ty::Int);
                self.store(&s, Val { t: Ty::Int, r });
            }
        }
        Ok(())
    }
    fn lower_async_file_int(&mut self, e: &Expr, args: &[Expr], binding: &str) -> Res<()> {
        let basename = self.expr(&args[0])?;
        let timeout = self.expr(&args[1])?;
        let offset = self.frame_slots.expect("validated task frame") * 8;
        let token_slot = self.frame_slot(Ty::Int);
        self.frame_io.push(offset);
        let token = self.temp();
        self.line(format!(
            "{token} = call i64 @tern_async_fs_int_begin(ptr {}, i64 {})",
            basename.r, timeout.r
        ));
        self.store(
            &token_slot,
            Val {
                t: Ty::Int,
                r: token,
            },
        );
        self.task_state += 1;
        self.line(format!("store i64 {}, ptr %frame", self.task_state));
        self.term("ret i64 0");
        self.block(&format!("state{}", self.task_state));
        let token = self.load(token_slot.clone());
        let out = self.temp();
        self.line(format!("{out} = getelementptr i64, ptr %frame, i64 2"));
        let status = self.temp();
        self.line(format!(
            "{status} = call i64 @tern_async_fs_int_poll(i64 {}, ptr {out})",
            token.r
        ));
        let pending = self.temp();
        self.line(format!("{pending} = icmp eq i64 {status}, -1"));
        let wait = self.lbl();
        let done = self.lbl();
        self.term(format!("br i1 {pending}, label %{wait}, label %{done}"));
        self.block(&wait);
        self.term("ret i64 10");
        self.block(&done);
        self.store(
            &token_slot,
            Val {
                t: Ty::Int,
                r: "0".into(),
            },
        );
        let word = self.temp();
        self.line(format!("{word} = load i64, ptr {out}"));
        let tag = self.temp();
        self.line(format!("{tag} = icmp eq i64 {status}, 1"));
        let value = self.temp();
        self.line(format!("{value} = select i1 {tag}, i64 {word}, i64 0"));
        let t = self.a.expr[e.id];
        let tagged = self.temp();
        self.line(format!(
            "{tagged} = insertvalue {} zeroinitializer, i1 {tag}, 0",
            irty(t)
        ));
        let result = self.temp();
        self.line(format!(
            "{result} = insertvalue {} {tagged}, i64 {value}, 1",
            irty(t)
        ));
        let slot = self.slot(binding, t);
        self.store(&slot, Val { t, r: result });
        Ok(())
    }
    fn stmts(&mut self, b: &[Stmt]) -> Res<()> {
        for st in b {
            self.charge_http();
            match &st.kind {
                StmtKind::Let(n, _, _, _, e) => {
                    let v = self.expr(e)?;
                    let s = self.slot(n, v.t);
                    self.store(&s, v);
                }
                StmtKind::Unpack(bindings, e) => {
                    let v = self.expr(e)?;
                    let Ty::OwnerRecord(id) = v.t else {
                        unreachable!()
                    };
                    let layout = self.a.own_records[&id].clone();
                    let resolved = layout.unpack(bindings).expect("validated unpack");
                    for (i, (f, n)) in layout.fields().iter().zip(resolved).enumerate() {
                        if n.is_some() || f.ty.heap_owner() {
                            let field = self.temp();
                            self.line(format!("{field} = extractvalue {} {}, {i}", irty(v.t), v.r));
                            if let Some(n) = n {
                                let slot = self.slot(n, f.ty);
                                self.store(&slot, Val { t: f.ty, r: field });
                            } else {
                                self.drop_heap_handle(f.ty, &field);
                            }
                        }
                    }
                }
                StmtKind::Assign(n, op, e) => {
                    let s = self.get(n);
                    let v = if op == "=" {
                        self.expr(e)?
                    } else {
                        let a = self.load(s.clone());
                        let b = self.expr(e)?;
                        self.calc(&op[..1], a, b)
                    };
                    self.dispose(&s);
                    self.store(&s, v);
                }
                StmtKind::SetIndex(n, i, e) => {
                    let slot = self.get(n);
                    if let Some(k) = slot.t.list_item() {
                        let owner = self.load(slot);
                        let i = self.expr(i)?;
                        let kind = list_tag(k);
                        self.line(format!(
                            "call i64 @tern_list_typed_get(i64 {kind}, i64 {}, i64 {})",
                            owner.r, i.r
                        ));
                        let value = self.expr(e)?;
                        let value = self.list_bits(&value);
                        self.line(format!("call void @tern_list_typed_set(i64 {kind}, i64 {}, i64 {}, i64 {value})",owner.r,i.r));
                    } else {
                        let i = self.expr(i)?;
                        let p = self.array_ptr(&slot, i);
                        let v = self.expr(e)?;
                        self.store(&p, v);
                    }
                }
                StmtKind::SetField(n, f, e) => {
                    let slot = self.get(n);
                    let p = self.field_ptr(&slot, f);
                    let v = self.expr(e)?;
                    self.store(&p, v);
                }
                StmtKind::SetPlace(n, steps, e) => {
                    let mut place = self.get(n);
                    for step in steps {
                        place = match step {
                            PlaceStep::Field(f) => self.field_ptr(&place, f),
                            PlaceStep::Index(i) => {
                                let index = self.expr(i)?;
                                self.array_ptr(&place, index)
                            }
                        }
                    }
                    let v = self.expr(e)?;
                    self.store(&place, v);
                }
                StmtKind::ForEach(n, a, body) => {
                    let a = self.expr(a)?;
                    let Ty::Array(t, len) = a.t else {
                        unreachable!()
                    };
                    let arr = self.temp_slot(a.t);
                    self.store(&arr, a);
                    let idx = self.temp_slot(Ty::Int);
                    self.store(
                        &idx,
                        Val {
                            t: Ty::Int,
                            r: "0".into(),
                        },
                    );
                    self.scopes.push(HashMap::new());
                    let element = self.slot(n, t.ty());
                    let head = self.lbl();
                    let work = self.lbl();
                    let end = self.lbl();
                    self.jump(&head);
                    self.block(&head);
                    let i = self.load(idx.clone());
                    let cond = self.calc(
                        "<",
                        i.clone(),
                        Val {
                            t: Ty::Int,
                            r: len.to_string(),
                        },
                    );
                    self.term(format!("br i1 {}, label %{work}, label %{end}", cond.r));
                    self.block(&work);
                    self.charge_http();
                    let p = self.array_ptr(&arr, i.clone());
                    let v = self.load(p);
                    self.store(&element, v);
                    self.stmts(body)?;
                    if !self.ended {
                        self.drop_scope(self.scopes.len() - 1);
                        let v = self.calc(
                            "+",
                            i,
                            Val {
                                t: Ty::Int,
                                r: "1".into(),
                            },
                        );
                        self.store(&idx, v);
                        self.jump(&head);
                    }
                    self.scopes.pop();
                    self.block(&end);
                }
                StmtKind::Expr(e) => {
                    self.expr(e)?;
                }
                StmtKind::Await(_) | StmtKind::AwaitRecv(..) => self.lower_suspend(st)?,
                StmtKind::Return(e) => {
                    if self.frame_slots.is_some() {
                        if let Some(e) = e {
                            self.expr(e)?;
                        }
                        self.drop_all();
                        self.term("ret i64 -1");
                    } else if let Some(e) = e {
                        let v = self.expr(e)?;
                        self.drop_all();
                        if v.t == Ty::Unit {
                            self.term("ret void");
                        } else {
                            self.term(format!("ret {} {}", irty(v.t), v.r));
                        }
                    } else {
                        self.drop_all();
                        self.term("ret void");
                    }
                }
                StmtKind::Borrow(owner, alias, mutable, body) => {
                    let slot = self.get(owner);
                    let loan = match slot.t {
                        Ty::Owned(t) => Ty::Loan(t, *mutable),
                        Ty::Text | Ty::TextLoan(_) => Ty::TextLoan(*mutable),
                        Ty::List(k) | Ty::ListLoan(k, _) => Ty::ListLoan(k, *mutable),
                        _ => unreachable!(),
                    };
                    self.scopes.push(HashMap::new());
                    self.scopes
                        .last_mut()
                        .unwrap()
                        .insert(alias.clone(), Slot { t: loan, p: slot.p });
                    self.stmts(body)?;
                    self.pop_scope();
                }
                StmtKind::Match(e, arms) => {
                    let v = self.expr(e)?;
                    let tag = self.temp();
                    if matches!(v.t, Ty::HeapOption(_)) && !v.t.tagged_heap_variant() {
                        self.line(format!("{tag} = icmp ne i64 {}, 0", v.r));
                    } else {
                        self.line(format!("{tag} = extractvalue {} {}, 0", irty(v.t), v.r));
                    }
                    let yes = self.lbl();
                    let no = self.lbl();
                    let end = self.lbl();
                    self.term(format!("br i1 {tag}, label %{yes}, label %{no}"));
                    let mut all = true;
                    for (active, label) in [(true, &yes), (false, &no)] {
                        self.block(label);
                        let arm = arms
                            .iter()
                            .find(|a| (["Some", "Ok"].contains(&a.variant.as_str())) == active)
                            .unwrap();
                        self.scopes.push(HashMap::new());
                        let previous = self.persistent_depth;
                        self.persistent_depth = if self.frame_slots.is_some()
                            && crate::async_check::has_suspend(&arm.body)
                        {
                            Some(self.scopes.len())
                        } else {
                            None
                        };
                        if let Ty::HeapOption(payload) = v.t {
                            if active {
                                let r = if v.t.tagged_heap_variant() {
                                    let r = self.temp();
                                    self.line(format!(
                                        "{r} = extractvalue {} {}, 1",
                                        irty(v.t),
                                        v.r
                                    ));
                                    r
                                } else {
                                    v.r.clone()
                                };
                                if let Some(n) = arm.binding.as_ref().filter(|n| n.as_str() != "_")
                                {
                                    let t = payload.ty();
                                    let slot = self.slot(n, t);
                                    self.store(&slot, Val { t, r });
                                } else {
                                    self.drop_heap_handle(payload.ty(), &r);
                                }
                            }
                        } else if let Ty::HeapResult(a, b) = v.t {
                            let (payload, i) = if active { (a, 1) } else { (b, 2) };
                            let binding = arm.binding.as_ref().filter(|n| n.as_str() != "_");
                            if binding.is_some() || payload.owner().is_some() {
                                let r = self.temp();
                                self.line(format!("{r} = extractvalue {} {}, {i}", irty(v.t), v.r));
                                if let Some(n) = binding {
                                    let t = payload.ty();
                                    let slot = self.slot(n, t);
                                    self.store(&slot, Val { t, r });
                                } else if let Some(owner) = payload.owner() {
                                    self.drop_heap_handle(owner.ty(), &r);
                                }
                            }
                        } else if let Some(n) = &arm.binding {
                            if n != "_" {
                                let (t, i) = match v.t {
                                    Ty::Option(t) => (t.ty(), 1),
                                    Ty::Result(a, b) => {
                                        if active {
                                            (a.ty(), 1)
                                        } else {
                                            (b.ty(), 2)
                                        }
                                    }
                                    _ => unreachable!(),
                                };
                                let r = self.temp();
                                self.line(format!("{r} = extractvalue {} {}, {i}", irty(v.t), v.r));
                                let slot = self.slot(n, t);
                                self.store(&slot, Val { t, r });
                            }
                        }
                        self.stmts(&arm.body)?;
                        self.pop_scope();
                        self.persistent_depth = previous;
                        all &= self.ended;
                        if !self.ended {
                            self.jump(&end);
                        }
                    }
                    if !all {
                        self.block(&end);
                    }
                }
                StmtKind::If(c, a, b) => {
                    let c = self.expr(c)?;
                    let yes = self.lbl();
                    let no = self.lbl();
                    let end = self.lbl();
                    self.term(format!("br i1 {}, label %{yes}, label %{no}", c.r));
                    self.block(&yes);
                    self.scoped(a)?;
                    let ar = self.ended;
                    if !ar {
                        self.jump(&end);
                    }
                    self.block(&no);
                    self.scoped(b)?;
                    let br = self.ended;
                    if !br {
                        self.jump(&end);
                    }
                    if !ar || !br {
                        self.block(&end);
                    }
                }
                StmtKind::While(c, b) => {
                    let (head, resume) = self.loop_head();
                    let body = self.lbl();
                    let end = self.lbl();
                    self.jump(&head);
                    self.block(&head);
                    let c = self.expr(c)?;
                    self.term(format!("br i1 {}, label %{body}, label %{end}", c.r));
                    self.block(&body);
                    self.charge_http();
                    self.scoped(b)?;
                    if !self.ended {
                        self.loop_backedge(&head, resume);
                    }
                    self.block(&end);
                }
                StmtKind::For(n, a, b, body) => {
                    let a = self.expr(a)?;
                    let stop = self.expr(b)?;
                    self.scopes.push(HashMap::new());
                    let previous = self.persistent_depth;
                    if self.frame_slots.is_some() {
                        self.persistent_depth = Some(self.scopes.len());
                    }
                    let s = self.slot(n, Ty::Int);
                    self.store(&s, a);
                    let (stop, stop_slot) = if self.frame_slots.is_some() {
                        let slot = self.frame_slot(Ty::Int);
                        self.store(&slot, stop);
                        (None, Some(slot))
                    } else {
                        (Some(stop), None)
                    };
                    let (head, resume) = self.loop_head();
                    let loop_body = self.lbl();
                    let end = self.lbl();
                    self.jump(&head);
                    self.block(&head);
                    let i = self.load(s.clone());
                    let stop = if let Some(slot) = stop_slot {
                        self.load(slot)
                    } else {
                        stop.expect("synchronous range bound")
                    };
                    let cond = self.calc("<", i, stop);
                    self.term(format!(
                        "br i1 {}, label %{loop_body}, label %{end}",
                        cond.r
                    ));
                    self.block(&loop_body);
                    self.charge_http();
                    self.stmts(body)?;
                    if !self.ended {
                        self.drop_scope(self.scopes.len() - 1);
                        let i = self.load(s.clone());
                        let v = self.calc(
                            "+",
                            i,
                            Val {
                                t: Ty::Int,
                                r: "1".into(),
                            },
                        );
                        self.store(&s, v);
                        self.loop_backedge(&head, resume);
                    }
                    self.scopes.pop();
                    self.persistent_depth = previous;
                    self.block(&end);
                }
            }
        }
        Ok(())
    }
}
pub fn generate(p: &Program, a: &Analysis) -> Res<String> {
    generate_for(p, a, false)
}
pub fn generate_for(p: &Program, a: &Analysis, wasm: bool) -> Res<String> {
    generate_with_ports(p, a, wasm, &[])
}
pub fn generate_with_ports(p: &Program, a: &Analysis, wasm: bool, ports: &[u16]) -> Res<String> {
    generate_target(p, a, wasm, ports, false)
}
/// Native Windows memory runtime ABI. Unported effects remain fail-closed.
pub fn generate_windows(p: &Program, a: &Analysis) -> Res<String> {
    if a.http || a.db || a.ui || a.api || a.fs_read {
        return Err(crate::Error::at(
            "TERN-E0601",
            Span::default(),
            "runtime capability not yet ported to native Windows",
        ));
    }
    generate_target(p, a, false, &[], true)
}
/// Windows native backend uses the same manifest-checked port lowering as Linux.
pub fn generate_windows_backend(p: &Program, a: &Analysis, ports: &[u16]) -> Res<String> {
    if a.ui || a.api || a.fs_read || !crate::effects::analyze(p).windows_backend_supported() {
        return Err(crate::Error::at(
            "TERN-E0601",
            Span::default(),
            "runtime capability not yet ported to native Windows",
        ));
    }
    generate_target(p, a, false, ports, true)
}
fn generate_target(
    p: &Program,
    a: &Analysis,
    wasm: bool,
    ports: &[u16],
    windows: bool,
) -> Res<String> {
    if ((a.http || a.db || a.task || a.fs_read || a.process_args || a.stdin_read) && wasm)
        || ((a.ui || a.api) && !wasm)
    {
        return Err(crate::Error::at(
            "TERN-E0402",
            Span::default(),
            "std.http/std.db/std.task/std.fs/std.io require native, std.ui/std.api require wasm",
        ));
    }
    if a.api && a.api_metadata.is_none() {
        return Err(crate::Error::at(
            "TERN-E0250",
            Span::default(),
            "frontend API contracts must be verified before codegen",
        ));
    }
    let text_plan = TextPlan::lower(p, a)?;
    let mut layouts = crate::layout::Layouts::new(&p.records)?;
    let mut layout_words = HashMap::new();
    for t in a
        .expr
        .iter()
        .chain(
            a.funcs
                .values()
                .flat_map(|sig| sig.args.iter().chain(std::iter::once(&sig.ret))),
        )
        .chain(
            p.records
                .iter()
                .flat_map(|r| r.fields.iter().map(|(_, t)| t)),
        )
    {
        if t.is_aggregate() || matches!(t, Ty::OwnerRecord(_)) {
            layout_words.insert(*t, layouts.checked(*t, Span::default())?.words);
        }
    }
    let mut task_plans = HashMap::new();
    let mut task_slots = HashMap::new();
    let mut task_cleanup = std::collections::HashSet::new();
    for f in p.functions.iter().filter(|f| f.asynchronous) {
        let plan = crate::async_check::TaskFramePlan::new(f, a, &mut layouts)?;
        // Match payloads can have types not appearing as standalone
        // expressions. Retain those exact planned frame layouts as well.
        for (&ty, &words) in &plan.aggregate_words {
            layout_words.entry(ty).or_insert(words);
        }
        task_slots.insert(f.name.clone(), 3 + f.params.len() + plan.cells);
        if plan.owns_heap || plan.io_tokens != 0 {
            task_cleanup.insert(f.name.clone());
        }
        task_plans.insert(f.name.clone(), plan);
    }
    let async_file = task_plans.values().any(|plan| plan.io_tokens != 0);
    let mut m = Module {
        wasm,
        windows,
        layout_words,
        api_adapters: HashMap::new(),
        task_slots,
        task_cleanup,
        records: p.records.iter().map(|r| (r.id, r.clone())).collect(),
        globals: Vec::new(),
        strings: HashMap::new(),
        funcs: Vec::new(),
    };
    for f in &p.functions {
        if f.asynchronous {
            let slots = m.task_slots[&f.name];
            let plan = &task_plans[&f.name];
            let mut b = Builder::new(&mut m, a, &text_plan);
            b.frame_slots = Some(3);
            for (n, _) in &f.params {
                // Runtime initializes the independent frame before state0.
                b.slot(n, Ty::Int);
            }
            b.block("state0");
            for st in &f.body {
                if matches!(st.kind, StmtKind::Await(_) | StmtKind::AwaitRecv(..)) {
                    b.lower_suspend(st)?;
                } else {
                    b.stmts(std::slice::from_ref(st))?;
                }
            }
            if !b.ended {
                b.drop_all();
                b.term("ret i64 -1");
            }
            b.check_frame(f.s)?;
            if b.frame_slots != Some(slots) || b.task_state != plan.suspensions {
                return Err(crate::Error::at(
                    "TERN-E0220",
                    f.s,
                    "async frame plan and lowering disagree",
                ));
            }
            let mut cases = String::new();
            for i in 0..=b.task_state {
                use std::fmt::Write;
                writeln!(&mut cases, "    i64 {i}, label %state{i}").unwrap();
            }
            let src=format!("define internal i64 {}(ptr %frame) {{\nentry:\n{}  %state = load i64, ptr %frame\n  switch i64 %state, label %invalid [\n{cases}  ]\ninvalid:\n  ret i64 -2\n{}\n}}\n",name(&f.name),b.alloc,b.body);
            if b.frame_owners.is_empty() == plan.owns_heap || b.frame_io.len() != plan.io_tokens {
                return Err(crate::Error::at(
                    "TERN-E0220",
                    f.s,
                    "async owner frame cleanup plan disagrees",
                ));
            }
            let mut cleanup = String::new();
            if plan.owns_heap || plan.io_tokens != 0 {
                use std::fmt::Write;
                writeln!(
                    &mut cleanup,
                    "define internal void {}_cleanup(ptr %frame) {{\nentry:",
                    name(&f.name)
                )
                .unwrap();
                for (j, (offset, ty)) in b.frame_owners.iter().rev().enumerate() {
                    writeln!(&mut cleanup,"  %p{j} = getelementptr i8, ptr %frame, i64 {offset}\n  %h{j} = load i64, ptr %p{j}").unwrap();
                    match ty {
                        Ty::Text => {
                            writeln!(&mut cleanup, "  call void @tern_text_drop(i64 %h{j})")
                                .unwrap()
                        }
                        Ty::List(k) => writeln!(
                            &mut cleanup,
                            "  call void @tern_list_typed_drop(i64 {}, i64 %h{j})",
                            list_tag(*k)
                        )
                        .unwrap(),
                        _ => unreachable!("validated direct owner"),
                    }
                    writeln!(&mut cleanup, "  store i64 0, ptr %p{j}").unwrap();
                }
                for (j, offset) in b.frame_io.iter().rev().enumerate() {
                    writeln!(&mut cleanup,"  %io_p{j} = getelementptr i8, ptr %frame, i64 {offset}\n  %io_t{j} = load i64, ptr %io_p{j}\n  call void @tern_async_fs_int_cancel(i64 %io_t{j})\n  store i64 0, ptr %io_p{j}").unwrap();
                }
                cleanup.push_str("  ret void\n}\n");
            }
            m.funcs.push(src);
            if !cleanup.is_empty() {
                m.funcs.push(cleanup);
            }
            continue;
        }
        let sig = &a.funcs[&f.name];
        let params = sig
            .args
            .iter()
            .enumerate()
            .map(|(i, t)| format!("{} %arg{i}", irty(*t)))
            .collect::<Vec<_>>()
            .join(", ");
        let mut b = Builder::new(&mut m, a, &text_plan);
        b.charge_http();
        for (i, ((n, _), t)) in f.params.iter().zip(&sig.args).enumerate() {
            let s = b.slot(n, *t);
            b.store(
                &s,
                Val {
                    t: *t,
                    r: format!("%arg{i}"),
                },
            );
        }
        b.stmts(&f.body)?;
        if !b.ended {
            b.drop_all();
            b.term("ret void");
        }
        b.check_frame(f.s)?;
        let src = format!(
            "define internal {} {}({params}) {{\nentry:\n{}{}\n}}\n",
            irty(sig.ret),
            name(&f.name),
            b.alloc,
            b.body
        );
        m.funcs.push(src);
    }
    let mut b = Builder::new(&mut m, a, &text_plan);
    if a.process_args {
        b.line("call void @tern_io_init_args(i32 %argc, ptr %argv)");
    }
    b.stmts(&p.entry)?;
    b.drop_all();
    if a.funcs.contains_key("main") {
        b.line(format!("call void {}()", name("main")));
    }
    b.term("ret i32 0");
    b.check_frame(Span::default())?;
    let entry_name = if wasm { "tern_main" } else { "main" };
    let entry_params = if a.process_args {
        "i32 %argc, ptr %argv"
    } else {
        ""
    };
    let main = format!(
        "define i32 @{entry_name}({entry_params}) {{\nentry:\n{}{}\n}}\n",
        b.alloc, b.body
    );
    m.funcs.push(main);
    let message = "TERN-R0001: integer overflow or division by zero\n";
    let msg = if wasm {
        String::new()
    } else {
        m.string(message)
    };
    let bound_message = "TERN-R0002: array index out of bounds\n";
    let bound_msg = if wasm {
        String::new()
    } else {
        m.string(bound_message)
    };
    let assertion = "TERN-R0003: assertion failed\n";
    let assertion_msg = if wasm {
        String::new()
    } else {
        m.string(assertion)
    };
    let mut ir = if wasm {
        String::from("declare void @tern_print_i64(i64)\ndeclare void @tern_print_f64(double)\ndeclare void @tern_print_str(ptr)\ndeclare void @tern_print_bool(i32)\ndeclare void @tern_print_newline()\ndeclare i32 @tern_strcmp(ptr, ptr)\ndeclare void @tern_trap() noreturn\ndeclare void @tern_bounds_trap() noreturn\ndeclare void @tern_assert_trap() noreturn\n")
    } else if windows {
        String::from("target triple = \"x86_64-w64-windows-gnu\"\ndeclare void @tern_win_print_cstr(ptr)\ndeclare i32 @printf(ptr, ...)\ndeclare i32 @putchar(i32)\ndeclare i32 @strcmp(ptr, ptr)\ndeclare i32 @_write(i32, ptr, i32)\ndeclare void @exit(i32) noreturn\n")
    } else {
        String::from("declare i32 @printf(ptr, ...)\ndeclare i32 @putchar(i32)\ndeclare i32 @strcmp(ptr, ptr)\ndeclare i64 @write(i32, ptr, i64)\ndeclare void @exit(i32) noreturn\n")
    };
    if a.process_args {
        ir.push_str("declare void @tern_io_init_args(i32,ptr)\ndeclare i64 @tern_io_arg_count()\ndeclare i64 @tern_io_arg(i64)\n");
    }
    if a.stdin_read {
        ir.push_str("declare i64 @tern_io_read_stdin()\n");
    }
    if a.json_query {
        ir.push_str("declare i32 @tern_json_valid(i64)\ndeclare i32 @tern_json_exists(i64,ptr)\ndeclare i32 @tern_json_is_null(i64,ptr)\ndeclare i64 @tern_json_get_int(i64,ptr)\ndeclare double @tern_json_get_float(i64,ptr)\ndeclare i32 @tern_json_get_bool(i64,ptr)\ndeclare i64 @tern_json_get_text(i64,ptr)\ndeclare i64 @tern_json_size(i64,ptr)\ndeclare i64 @tern_json_quote(i64)\n");
    }
    if a.fs_read {
        ir.push_str("declare i64 @tern_fs_read_text(ptr)\n");
    }
    if async_file {
        ir.push_str("declare i64 @tern_async_fs_int_begin(ptr, i64)\ndeclare i64 @tern_async_fs_int_poll(i64, ptr)\ndeclare void @tern_async_fs_int_cancel(i64)\n");
    }
    if text_plan.0.values().any(|i| i.op == TextOp::ParseFloat) {
        ir.push_str("declare i64 @tern_text_parse_float_valid(i64)\ndeclare double @tern_text_parse_float_value(i64)\n");
    }
    if a.text {
        ir.push_str("declare i64 @tern_text_new(ptr)\ndeclare i64 @tern_text_from_int(i64)\ndeclare i64 @tern_text_from_bool(i64)\ndeclare i64 @tern_text_parse_int_valid(i64)\ndeclare i64 @tern_text_parse_int_value(i64)\ndeclare i64 @tern_text_parse_bool_word(i64)\ndeclare i64 @tern_text_trim(i64)\ndeclare i64 @tern_text_clone(i64)\ndeclare i64 @tern_text_bytes(i64)\ndeclare i64 @tern_text_chars(i64)\ndeclare i32 @tern_text_equals(i64,ptr)\ndeclare void @tern_text_append(i64,ptr)\ndeclare void @tern_text_print(i64)\ndeclare i64 @tern_text_live()\ndeclare i32 @tern_text_contains(i64,ptr)\ndeclare i64 @tern_text_find(i64,ptr)\ndeclare i64 @tern_text_slice(i64,i64,i64)\ndeclare i64 @tern_text_concat(i64,i64)\ndeclare void @tern_text_append_text(i64,i64)\ndeclare i64 @tern_text_replace(i64,ptr,ptr)\ndeclare void @tern_text_drop(i64)\n");
    }
    if a.list {
        ir.push_str("declare i64 @tern_list_list()\ndeclare i64 @tern_list_clone(i64)\ndeclare i64 @tern_list_len(i64)\ndeclare i64 @tern_list_get(i64,i64)\ndeclare void @tern_list_set(i64,i64,i64)\ndeclare void @tern_list_push(i64,i64)\ndeclare i64 @tern_list_pop(i64)\ndeclare void @tern_list_clear(i64)\ndeclare i64 @tern_list_live()\ndeclare void @tern_list_drop(i64)\ndeclare i64 @tern_list_typed_list(i64)\ndeclare i64 @tern_list_typed_clone(i64,i64)\ndeclare i64 @tern_list_typed_len(i64,i64)\ndeclare i64 @tern_list_typed_get(i64,i64,i64)\ndeclare void @tern_list_typed_set(i64,i64,i64,i64)\ndeclare void @tern_list_typed_push(i64,i64,i64)\ndeclare i64 @tern_list_typed_pop(i64,i64)\ndeclare void @tern_list_typed_clear(i64,i64)\ndeclare void @tern_list_typed_drop(i64,i64)\n");
    }
    if a.task {
        ir.push_str("declare i64 @tern_task_run(ptr, i64, i64)\ndeclare i64 @tern_task_run_int(ptr, i64, i64)\n");
        if !m.task_cleanup.is_empty() {
            ir.push_str("declare i64 @tern_task_run_owned(ptr, i64, i64)\ndeclare i64 @tern_task_run_owned_int(ptr, i64, i64)\n");
        }
    }
    if text_plan.0.values().any(|i| {
        matches!(
            i.op,
            TextOp::PgBindText
                | TextOp::PgBindIntText
                | TextOp::PgQueryText
                | TextOp::PgQueryTextInt
                | TextOp::PgQueryTextOwned
        )
    }) {
        ir.push_str("declare i64 @tern_db_pg_bind_text_owned(ptr,i64)\ndeclare i64 @tern_db_pg_bind_int_text(ptr,i64,i64)\ndeclare i64 @tern_db_pg_query_text(ptr)\ndeclare i64 @tern_db_pg_query_text_int(ptr,i64)\ndeclare i64 @tern_db_pg_query_text_owned(ptr,i64)\n");
    }
    if a.db {
        ir.push_str("declare i64 @tern_db_exec(ptr)\ndeclare i64 @tern_db_bind_int(ptr,i64)\ndeclare i64 @tern_db_bind_text(ptr,ptr)\ndeclare i64 @tern_db_query(ptr)\ndeclare i64 @tern_db_query_int(ptr,i64)\ndeclare i64 @tern_db_open_store(ptr)\ndeclare i64 @tern_db_pg_open(ptr)\ndeclare i64 @tern_db_pg_query(ptr)\ndeclare i64 @tern_db_pg_query_int(ptr,i64)\ndeclare i64 @tern_db_pg_exec(ptr)\ndeclare i64 @tern_db_pg_bind_int(ptr,i64)\ndeclare i64 @tern_db_firestore_cloud_open(ptr,ptr)\ndeclare i64 @tern_db_firestore_cloud_get_int(ptr,ptr)\ndeclare i64 @tern_db_firestore_cloud_try_get_int(ptr,ptr,ptr)\ndeclare i64 @tern_db_firestore_cloud_exists(ptr,ptr)\ndeclare i64 @tern_db_firestore_cloud_insert_int(ptr,ptr,i64)\ndeclare i64 @tern_db_firestore_cloud_get_bool(ptr,ptr)\ndeclare i64 @tern_db_firestore_cloud_insert_bool(ptr,ptr,i64)\ndeclare i64 @tern_db_firestore_cloud_update_int(ptr,ptr,i64,i64)\ndeclare i64 @tern_db_firestore_cloud_delete_int(ptr,ptr,i64)\ndeclare i64 @tern_db_firestore_cloud_update_bool(ptr,ptr,i64,i64)\ndeclare i64 @tern_db_firestore_cloud_delete_bool(ptr,ptr,i64)\ndeclare i64 @tern_db_firestore_open(ptr)\ndeclare i64 @tern_db_firestore_get_int(ptr,ptr)\ndeclare i64 @tern_db_firestore_try_get_int(ptr,ptr,ptr)\ndeclare i64 @tern_db_firestore_exists(ptr,ptr)\ndeclare i64 @tern_db_firestore_insert_int(ptr,ptr,i64)\ndeclare i64 @tern_db_firestore_get_bool(ptr,ptr)\ndeclare i64 @tern_db_firestore_insert_bool(ptr,ptr,i64)\ndeclare i64 @tern_db_firestore_update_int(ptr,ptr,i64,i64)\ndeclare i64 @tern_db_firestore_delete_int(ptr,ptr,i64)\ndeclare i64 @tern_db_firestore_update_bool(ptr,ptr,i64,i64)\ndeclare i64 @tern_db_firestore_delete_bool(ptr,ptr,i64)\ndeclare i64 @tern_db_mongo_open(ptr)\ndeclare i64 @tern_db_mongo_get_int(ptr,ptr)\ndeclare i64 @tern_db_mongo_exists(ptr,ptr)\ndeclare i64 @tern_db_mongo_insert_int(ptr,ptr,i64)\ndeclare i64 @tern_db_mongo_get_bool(ptr,ptr)\ndeclare i64 @tern_db_mongo_insert_bool(ptr,ptr,i64)\ndeclare i64 @tern_db_mongo_update_int(ptr,ptr,i64,i64)\ndeclare i64 @tern_db_mongo_delete_int(ptr,ptr,i64)\ndeclare i64 @tern_db_mongo_update_bool(ptr,ptr,i64,i64)\ndeclare i64 @tern_db_mongo_delete_bool(ptr,ptr,i64)\ndeclare i64 @tern_db_maria_open(ptr)\ndeclare i64 @tern_db_maria_query(ptr)\ndeclare i64 @tern_db_maria_query_int(ptr,i64)\ndeclare i64 @tern_db_maria_exec(ptr)\ndeclare i64 @tern_db_maria_bind_int(ptr,i64)\ndeclare i64 @tern_db_redis_open(ptr)\ndeclare i64 @tern_db_redis_set_int(ptr,i64)\ndeclare i64 @tern_db_redis_get_int(ptr)\ndeclare i64 @tern_db_redis_exists(ptr)\ndeclare i64 @tern_db_migrate(i64,ptr)\ndeclare i64 @tern_db_version()\ndeclare i64 @tern_db_bind2_int(ptr,i64,i64)\ndeclare i64 @tern_db_query2_int(ptr,i64,i64)\ndeclare i64 @tern_db_bind_text_owned(ptr,i64)\ndeclare i64 @tern_db_bind_int_text(ptr,i64,i64)\ndeclare i64 @tern_db_query_text(ptr)\ndeclare i64 @tern_db_query_text_int(ptr,i64)\ndeclare i64 @tern_db_query_text_owned(ptr,i64)\ndeclare i64 @tern_db_transaction(ptr,i64,i64)\n");
    }
    if a.http {
        if !wasm {
            ir.push_str("declare void @tern_http_charge()\n");
        }
        ir.push_str("declare i64 @tern_http_serve(i64, ptr, i64)\ndeclare i64 @tern_http_denied(i64)\ndefine internal i64 @tern_http_manifest_serve(i64 %p, ptr %body, i64 %max) {\nentry:\n  switch i64 %p, label %denied [\n");
        for port in ports
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
        {
            ir.push_str(&format!("    i64 {port}, label %allowed\n"));
        }
        ir.push_str("  ]\ndenied:\n  %no = call i64 @tern_http_denied(i64 %p)\n  ret i64 %no\nallowed:\n  %r = call i64 @tern_http_serve(i64 %p, ptr %body, i64 %max)\n  ret i64 %r\n}\n");
        ir.push_str("declare i64 @tern_http_route(i64, ptr, ptr, i64)\ndefine internal i64 @tern_http_manifest_route(i64 %p, ptr %path, ptr %callback, i64 %max) {\nentry:\n  switch i64 %p, label %denied [\n");
        for port in ports
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
        {
            ir.push_str(&format!("    i64 {port}, label %allowed\n"));
        }
        ir.push_str("  ]\ndenied:\n  %no = call i64 @tern_http_denied(i64 %p)\n  ret i64 %no\nallowed:\n  %r = call i64 @tern_http_route(i64 %p, ptr %path, ptr %callback, i64 %max)\n  ret i64 %r\n}\n");
        ir.push_str("declare i64 @tern_http_api(i64, ptr, ptr, i64)\ndefine internal i64 @tern_http_manifest_api(i64 %p, ptr %path, ptr %callback, i64 %max) {\nentry:\n  switch i64 %p, label %denied [\n");
        for port in ports
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
        {
            ir.push_str(&format!("    i64 {port}, label %allowed\n"));
        }
        ir.push_str("  ]\ndenied:\n  %no = call i64 @tern_http_denied(i64 %p)\n  ret i64 %no\nallowed:\n  %r = call i64 @tern_http_api(i64 %p, ptr %path, ptr %callback, i64 %max)\n  ret i64 %r\n}\n");
    }
    if !a.contracts.is_empty() {
        ir.push_str("declare void @tern_json_token(ptr,i32)\ndeclare void @tern_json_int(ptr,i64)\ndeclare void @tern_json_float(ptr,double)\ndeclare void @tern_json_bool(ptr,i32)\ndeclare void @tern_json_string(ptr,ptr)\ndeclare i64 @tern_http_typed(i64,ptr,ptr,ptr,i64)\ndefine internal i64 @tern_http_manifest_typed(i64 %p, ptr %path, ptr %callback, ptr %schema, i64 %max) {\nentry:\n  switch i64 %p, label %denied [\n");
        for port in ports
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
        {
            ir.push_str(&format!("    i64 {port}, label %allowed\n"));
        }
        ir.push_str("  ]\ndenied:\n  %no = call i64 @tern_http_denied(i64 %p)\n  ret i64 %no\nallowed:\n  %r = call i64 @tern_http_typed(i64 %p, ptr %path, ptr %callback, ptr %schema, i64 %max)\n  ret i64 %r\n}\n");
    }
    if a.contracts.values().any(|c| c.site.principal) {
        ir.push_str("declare i64 @tern_http_principal()\n");
    }
    for (auth, tls, principal, suffix) in [
        (false, false, false, ""),
        (true, false, false, "_auth"),
        (false, true, false, "_tls"),
        (true, true, false, "_tls_auth"),
        (true, true, true, "_tls_users"),
    ] {
        if !a.contracts.values().any(|c| {
            c.site.group.is_some()
                && c.site.authenticated == auth
                && c.site.tls == tls
                && c.site.principal == principal
        }) {
            continue;
        }
        ir.push_str(&format!("declare i64 @tern_http_routes{suffix}(i64,ptr,i64,i64)\ndefine internal i64 @tern_http_manifest_routes{suffix}(i64 %p, ptr %table, i64 %count, i64 %max) {{\nentry:\n  switch i64 %p, label %denied [\n"));
        for port in ports
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
        {
            ir.push_str(&format!("    i64 {port}, label %allowed\n"));
        }
        ir.push_str(&format!("  ]\ndenied:\n  %no = call i64 @tern_http_denied(i64 %p)\n  ret i64 %no\nallowed:\n  %r = call i64 @tern_http_routes{suffix}(i64 %p, ptr %table, i64 %count, i64 %max)\n  ret i64 %r\n}}\n"));
    }
    if a.contracts.values().any(|c| c.site.text) {
        ir.push_str("declare i64 @tern_text_from_bytes(ptr,i64)\ndeclare void @tern_text_emit(i64,ptr,ptr)\ndeclare void @tern_json_utf8(ptr,ptr,i64)\ndeclare i64 @tern_http_typed_text(i64,ptr,ptr,i32,i64)\ndefine internal i64 @tern_http_manifest_text(i64 %p, ptr %path, ptr %callback, i32 %method, i64 %max) {\nentry:\n  switch i64 %p, label %denied [\n");
        for port in ports
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
        {
            ir.push_str(&format!("    i64 {port}, label %allowed\n"));
        }
        ir.push_str("  ]\ndenied:\n  %no = call i64 @tern_http_denied(i64 %p)\n  ret i64 %no\nallowed:\n  %r = call i64 @tern_http_typed_text(i64 %p, ptr %path, ptr %callback, i32 %method, i64 %max)\n  ret i64 %r\n}\n");
    }
    if a.ui {
        ir.push_str("declare void @tern_ui_set_text(ptr, ptr)\ndeclare void @tern_ui_set_classes(ptr, ptr)\ndeclare void @tern_ui_set_int(ptr, i64)\ndeclare i64 @tern_ui_get_int(ptr)\ndeclare void @tern_ui_on_click(ptr, i32)\ndeclare void @tern_ui_on_click_int(ptr,i32,i64)\ndeclare void @tern_ui_remove(ptr)\ndeclare void @tern_ui_create(ptr, ptr, ptr, ptr)\ndeclare void @tern_ui_state_int(ptr,i64)\ndeclare i64 @tern_ui_read_state(ptr)\ndeclare void @tern_ui_set_state(ptr,i64)\ndeclare void @tern_ui_bind_int(ptr,ptr)\ndeclare void @tern_ui_input(ptr,ptr,i64)\ndeclare i64 @tern_ui_input_int(ptr)\ndeclare void @tern_ui_enabled(ptr,i32)\ndeclare void @tern_ui_input_text(ptr,ptr,ptr)\ndeclare i64 @tern_ui_read_text(ptr)\ndeclare void @tern_ui_set_text_owned(ptr,i64)\n");
        ir.push_str(
            "define void @tern_event(i32 %id) {\nentry:\n  switch i32 %id, label %invalid [\n",
        );
        for (i, _) in a.events.iter().enumerate() {
            ir.push_str(&format!("    i32 {i}, label %event{i}\n"));
        }
        ir.push_str("  ]\ninvalid:\n  ret void\n");
        for (i, f) in a.events.iter().enumerate() {
            ir.push_str(&format!(
                "event{i}:\n  call void {}()\n  ret void\n",
                name(f)
            ));
        }
        ir.push_str("}\n");
        if !a.int_events.is_empty() {
            ir.push_str(&format!(
                "define i32 @tern_event_int_count() {{ ret i32 {} }}\n",
                a.int_events.len()
            ));
            ir.push_str("define void @tern_event_int(i32 %id, i64 %context) {\nentry:\n  switch i32 %id, label %invalid [\n");
            for (i, _) in a.int_events.iter().enumerate() {
                ir.push_str(&format!("    i32 {i}, label %event{i}\n"));
            }
            ir.push_str("  ]\ninvalid:\n  call void @tern_assert_trap()\n  unreachable\n");
            for (i, f) in a.int_events.iter().enumerate() {
                ir.push_str(&format!(
                    "event{i}:\n  call void {}(i64 %context)\n  ret void\n",
                    name(f)
                ));
            }
            ir.push_str("}\n");
        }
    }
    for r in layouts.ordered() {
        ir.push_str(&format!(
            "%tern_record_{} = type {{ {} }}\n",
            r.id,
            r.fields
                .iter()
                .map(|(_, t)| irty(*t))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if a.api {
        let meta = m.string(a.api_metadata.as_deref().unwrap());
        ir.push_str(&format!("declare i64 @tern_api_start(i32,i64,ptr,i32)\ndeclare i64 @tern_api_get_word(i32,i32)\ndeclare i64 @tern_api_cancel()\ndefine ptr @tern_api_meta() {{\nentry:\n  ret ptr {meta}\n}}\n"));
        if a.api_sites.values().any(|site| site.site.text) {
            ir.push_str("declare i64 @tern_api_text_start(i32,i64,i64)\ndeclare i64 @tern_api_take_text(i32,i32)\n");
        }
        let mut complete = Builder::new(&mut m, a, &text_plan);
        complete.line("switch i32 %site, label %invalid [");
        for id in a.api_sites.keys() {
            complete.line(format!("  i32 {id}, label %api{id}"));
        }
        complete.term("]");
        complete.block("invalid");
        complete.term("ret void");
        for (id, site) in &a.api_sites {
            complete.block(&format!("api{id}"));
            let value = if site.site.text {
                let r = complete.temp();
                complete.line(format!(
                    "{r} = call i64 @tern_api_take_text(i32 %site, i32 %token)"
                ));
                Val { t: Ty::Text, r }
            } else {
                let mut index = 0;
                complete.wire_read(site.response, &mut index, true)
            };
            complete.line(format!(
                "call void {}(i64 %status, {} {})",
                name(&site.site.callback),
                irty(value.t),
                value.r
            ));
            complete.term("ret void");
        }
        ir.push_str(&format!("define void @tern_api_complete(i32 %site, i32 %token, i64 %status) {{\nentry:\n{}{}\n}}\n",complete.alloc,complete.body));
    }
    for g in &m.globals {
        ir.push_str(g);
        ir.push('\n');
    }
    if wasm {
        ir.push_str("define internal void @tern_arithmetic_error() noreturn {\nentry:\n  call void @tern_trap()\n  unreachable\n}\n");
    } else if windows {
        ir.push_str(&format!("define internal void @tern_arithmetic_error() noreturn {{\nentry:\n  call i32 @_write(i32 2, ptr {msg}, i32 {})\n  call void @exit(i32 70)\n  unreachable\n}}\n",message.len()));
    } else {
        ir.push_str(&format!("define internal void @tern_arithmetic_error() noreturn {{\nentry:\n  call i64 @write(i32 2, ptr {msg}, i64 {})\n  call void @exit(i32 70)\n  unreachable\n}}\n",message.len()));
    }
    if wasm {
        ir.push_str("define internal void @tern_bounds_error() noreturn {\nentry:\n  call void @tern_bounds_trap()\n  unreachable\n}\n");
    } else if windows {
        ir.push_str(&format!("define internal void @tern_bounds_error() noreturn {{\nentry:\n  call i32 @_write(i32 2, ptr {bound_msg}, i32 {})\n  call void @exit(i32 71)\n  unreachable\n}}\n",bound_message.len()));
    } else {
        ir.push_str(&format!("define internal void @tern_bounds_error() noreturn {{\nentry:\n  call i64 @write(i32 2, ptr {bound_msg}, i64 {})\n  call void @exit(i32 71)\n  unreachable\n}}\n",bound_message.len()));
    }
    ir.push_str(
        r#"define internal i64 @tern_check_bounds(i64 %i, i64 %len) {
entry:
  %ok = icmp ult i64 %i, %len
  br i1 %ok, label %good, label %bad
bad:
  call void @tern_bounds_error()
  unreachable
good:
  ret i64 %i
}
"#,
    );
    ir.push_str("declare double @llvm.sqrt.f64(double)\ndeclare double @llvm.fabs.f64(double)\ndefine internal i64 @tern_checked_abs(i64 %x) {\nentry:\n  %neg = icmp slt i64 %x, 0\n  br i1 %neg, label %negative, label %positive\nnegative:\n  %r = call i64 @tern_checked_sub(i64 0, i64 %x)\n  ret i64 %r\npositive:\n  ret i64 %x\n}\n");
    ir.push_str("define internal void @tern_assert(i1 %test) {\nentry:\n  br i1 %test, label %good, label %bad\ngood:\n  ret void\nbad:\n");
    if wasm {
        ir.push_str("  call void @tern_assert_trap()\n");
    } else if windows {
        ir.push_str(&format!(
            "  call i32 @_write(i32 2, ptr {assertion_msg}, i32 {})\n  call void @exit(i32 73)\n",
            assertion.len()
        ));
    } else {
        ir.push_str(&format!(
            "  call i64 @write(i32 2, ptr {assertion_msg}, i64 {})\n  call void @exit(i32 73)\n",
            assertion.len()
        ));
    }
    ir.push_str("  unreachable\n}\n");
    for (short, long) in [("add", "sadd"), ("sub", "ssub"), ("mul", "smul")] {
        if wasm && short == "mul" {
            ir.push_str(
                r#"define internal i64 @tern_checked_mul(i64 %a, i64 %b) {
entry:
  %az = icmp eq i64 %a, 0
  %bz = icmp eq i64 %b, 0
  %z = or i1 %az, %bz
  br i1 %z, label %zero, label %nonzero
zero:
  ret i64 0
nonzero:
  %ap = icmp sgt i64 %a, 0
  %bp = icmp sgt i64 %b, 0
  br i1 %ap, label %a_positive, label %a_negative
a_positive:
  br i1 %bp, label %both_positive, label %mixed_a_positive
both_positive:
  %max_by_b = sdiv i64 9223372036854775807, %b
  %bad1 = icmp sgt i64 %a, %max_by_b
  br i1 %bad1, label %trap, label %ok
mixed_a_positive:
  %min_by_a = sdiv i64 -9223372036854775808, %a
  %bad2 = icmp slt i64 %b, %min_by_a
  br i1 %bad2, label %trap, label %ok
a_negative:
  br i1 %bp, label %mixed_b_positive, label %both_negative
mixed_b_positive:
  %min_by_b = sdiv i64 -9223372036854775808, %b
  %bad3 = icmp slt i64 %a, %min_by_b
  br i1 %bad3, label %trap, label %ok
both_negative:
  %max_by_neg_b = sdiv i64 9223372036854775807, %b
  %bad4 = icmp slt i64 %a, %max_by_neg_b
  br i1 %bad4, label %trap, label %ok
trap:
  call void @tern_arithmetic_error()
  unreachable
ok:
  %r = mul i64 %a, %b
  ret i64 %r
}
"#,
            );
            continue;
        }
        ir.push_str(&format!("declare {{i64, i1}} @llvm.{long}.with.overflow.i64(i64, i64)\ndefine internal i64 @tern_checked_{short}(i64 %a, i64 %b) {{\nentry:\n  %pair = call {{i64, i1}} @llvm.{long}.with.overflow.i64(i64 %a, i64 %b)\n  %val = extractvalue {{i64, i1}} %pair, 0\n  %bad = extractvalue {{i64, i1}} %pair, 1\n  br i1 %bad, label %trap, label %ok\ntrap:\n  call void @tern_arithmetic_error()\n  unreachable\nok:\n  ret i64 %val\n}}\n"));
    }
    for (short, op) in [("div", "sdiv"), ("rem", "srem")] {
        ir.push_str(&format!("define internal i64 @tern_checked_{short}(i64 %a, i64 %b) {{\nentry:\n  %zero = icmp eq i64 %b, 0\n  %min = icmp eq i64 %a, -9223372036854775808\n  %neg = icmp eq i64 %b, -1\n  %ov = and i1 %min, %neg\n  %bad = or i1 %zero, %ov\n  br i1 %bad, label %trap, label %ok\ntrap:\n  call void @tern_arithmetic_error()\n  unreachable\nok:\n  %r = {op} i64 %a, %b\n  ret i64 %r\n}}\n"));
    }
    for f in m.funcs {
        ir.push_str(&f);
    }
    Ok(ir)
}
