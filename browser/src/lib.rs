//! Offline scalar playground: same syntax/type checker, bounded evaluator.
//! Not a substitute for native compilation and never executes external effects.
use std::{cell::RefCell, collections::HashMap};
use tern_compiler::{
    semantic::{self, Part},
    syntax::{self, Expr, ExprKind as E, Function, Program, Stmt, StmtKind as S, Ty},
};

const MAX_SOURCE: usize = 16 * 1024;
const MAX_OUTPUT: usize = 16 * 1024;
const MAX_EXPR: usize = 2048;
const FUEL: u32 = 50000;
const DEPTH: usize = 64;

type R<T> = Result<T, String>;
#[derive(Clone, Debug)]
enum V {
    Int(i64),
    Float(f64),
    Bool(bool),
    Str(String),
    Unit,
}
impl V {
    fn boolean(&self) -> R<bool> {
        if let V::Bool(x) = self {
            Ok(*x)
        } else {
            Err("expected Bool".into())
        }
    }
    fn integer(&self) -> R<i64> {
        if let V::Int(x) = self {
            Ok(*x)
        } else {
            Err("expected Int".into())
        }
    }
    fn display(&self) -> R<String> {
        Ok(match self {
            V::Int(x) => x.to_string(),
            V::Float(x) => {
                if x.is_nan() {
                    "NaN".into()
                } else if *x == f64::INFINITY {
                    "Infinity".into()
                } else if *x == f64::NEG_INFINITY {
                    "-Infinity".into()
                } else {
                    x.to_string()
                }
            }
            V::Bool(x) => x.to_string(),
            V::Str(x) => x.clone(),
            V::Unit => return Err("cannot print Unit".into()),
        })
    }
}
#[derive(Clone)]
struct Slot {
    value: V,
    mutable: bool,
}
type Env = Vec<HashMap<String, Slot>>;
fn find<'a>(env: &'a Env, n: &str) -> R<&'a Slot> {
    env.iter()
        .rev()
        .find_map(|s| s.get(n))
        .ok_or_else(|| format!("unknown name {n}"))
}
fn assign(env: &mut Env, n: &str, value: V) -> R<()> {
    let slot = env
        .iter_mut()
        .rev()
        .find_map(|s| s.get_mut(n))
        .ok_or_else(|| format!("unknown name {n}"))?;
    if !slot.mutable {
        return Err(format!("immutable binding {n}"));
    }
    slot.value = value;
    Ok(())
}
fn bind(env: &mut Env, n: &str, value: V, mutable: bool) -> R<()> {
    let scope = env.last_mut().ok_or("missing scope")?;
    if scope.contains_key(n) {
        return Err("duplicate binding".into());
    }
    scope.insert(n.into(), Slot { value, mutable });
    Ok(())
}
fn arithmetic(op: &str, a: V, b: V) -> R<V> {
    use V::*;
    Ok(match (a, b, op) {
        (Int(x), Int(y), "+") => Int(x.checked_add(y).ok_or("TERN-R0001: integer overflow")?),
        (Int(x), Int(y), "-") => Int(x.checked_sub(y).ok_or("TERN-R0001: integer overflow")?),
        (Int(x), Int(y), "*") => Int(x.checked_mul(y).ok_or("TERN-R0001: integer overflow")?),
        (Int(x), Int(y), "/") => Int(x
            .checked_div(y)
            .ok_or("TERN-R0001: invalid integer division")?),
        (Int(x), Int(y), "%") => Int(x
            .checked_rem(y)
            .ok_or("TERN-R0001: invalid integer remainder")?),
        (Int(x), Int(y), "==") => Bool(x == y),
        (Int(x), Int(y), "!=") => Bool(x != y),
        (Int(x), Int(y), "<") => Bool(x < y),
        (Int(x), Int(y), "<=") => Bool(x <= y),
        (Int(x), Int(y), ">") => Bool(x > y),
        (Int(x), Int(y), ">=") => Bool(x >= y),
        (Float(x), Float(y), "+") => Float(x + y),
        (Float(x), Float(y), "-") => Float(x - y),
        (Float(x), Float(y), "*") => Float(x * y),
        (Float(x), Float(y), "/") => Float(x / y),
        (Float(x), Float(y), "==") => Bool(x == y),
        (Float(x), Float(y), "!=") => Bool(x != y),
        (Float(x), Float(y), "<") => Bool(x < y),
        (Float(x), Float(y), "<=") => Bool(x <= y),
        (Float(x), Float(y), ">") => Bool(x > y),
        (Float(x), Float(y), ">=") => Bool(x >= y),
        (Bool(x), Bool(y), "==") => Bool(x == y),
        (Bool(x), Bool(y), "!=") => Bool(x != y),
        (Str(x), Str(y), "==") => Bool(x == y),
        (Str(x), Str(y), "!=") => Bool(x != y),
        _ => return Err("unsupported scalar operator".into()),
    })
}
struct Engine<'a> {
    funcs: HashMap<&'a str, &'a Function>,
    fuel: u32,
    output: String,
    depth: usize,
}
impl Engine<'_> {
    fn tick(&mut self) -> R<()> {
        self.fuel = self
            .fuel
            .checked_sub(1)
            .ok_or("TERN-B0002: playground work limit reached")?;
        Ok(())
    }
    fn append(&mut self, text: &str) -> R<()> {
        if self.output.len().saturating_add(text.len()) > MAX_OUTPUT {
            return Err("TERN-B0003: playground output limit reached".into());
        }
        self.output.push_str(text);
        Ok(())
    }
    fn expr(&mut self, e: &Expr, env: &mut Env) -> R<V> {
        self.tick()?;
        match &e.kind {
            E::Int(x) => Ok(V::Int(*x)),
            E::Float(x) => Ok(V::Float(*x)),
            E::Bool(x) => Ok(V::Bool(*x)),
            E::Str(x) => Ok(V::Str(x.clone())),
            E::Name(n) => Ok(find(env, n)?.value.clone()),
            E::Unary(op, x) => {
                let v = self.expr(x, env)?;
                match (op.as_str(), v) {
                    ("-", V::Int(x)) => Ok(V::Int(
                        x.checked_neg().ok_or("TERN-R0001: integer overflow")?,
                    )),
                    ("-", V::Float(x)) => Ok(V::Float(-x)),
                    ("!", V::Bool(x)) => Ok(V::Bool(!x)),
                    _ => Err("unsupported unary operator".into()),
                }
            }
            E::Binary(op, a, b) => {
                let x = self.expr(a, env)?;
                if op == "&&" {
                    return Ok(V::Bool(x.boolean()? && self.expr(b, env)?.boolean()?));
                }
                if op == "||" {
                    return Ok(V::Bool(x.boolean()? || self.expr(b, env)?.boolean()?));
                }
                let y = self.expr(b, env)?;
                arithmetic(op, x, y)
            }
            E::Call(n, args) if n == "print" => {
                if let E::Str(s) = &args[0].kind {
                    for p in semantic::interpolation(s, e.s).map_err(|x| x.to_string())? {
                        match p {
                            Part::Text(t) => self.append(&t)?,
                            Part::Name(n) => self.append(&find(env, &n)?.value.display()?)?,
                        }
                    }
                } else {
                    let text = self.expr(&args[0], env)?.display()?;
                    self.append(&text)?;
                }
                self.append("\n")?;
                Ok(V::Unit)
            }
            E::Call(n, args) if n == "assert" => {
                if !self.expr(&args[0], env)?.boolean()? {
                    return Err("TERN-R0003: assertion failed".into());
                }
                Ok(V::Unit)
            }
            E::Call(n, args) => {
                let f = *self
                    .funcs
                    .get(n.as_str())
                    .ok_or_else(|| format!("TERN-B0001: unsupported function {n}"))?;
                if self.depth >= DEPTH {
                    return Err("TERN-B0002: playground call-depth limit reached".into());
                }
                let mut values = Vec::with_capacity(args.len());
                for arg in args {
                    values.push(self.expr(arg, env)?);
                }
                let mut frame = vec![HashMap::new()];
                for ((n, _), v) in f.params.iter().zip(values) {
                    bind(&mut frame, n, v, false)?;
                }
                self.depth += 1;
                let r = self.block(&f.body, &mut frame);
                self.depth -= 1;
                Ok(r?.unwrap_or(V::Unit))
            }
            _ => Err("TERN-B0001: unsupported expression in scalar playground".into()),
        }
    }
    fn block(&mut self, ss: &[Stmt], env: &mut Env) -> R<Option<V>> {
        env.push(HashMap::new());
        let result = (|| {
            for s in ss {
                self.tick()?;
                match &s.kind {
                    S::Let(n, m, _, _, e) => {
                        let v = self.expr(e, env)?;
                        bind(env, n, v, *m)?;
                    }
                    S::Assign(n, op, e) => {
                        let right = self.expr(e, env)?;
                        let value = if op == "=" {
                            right
                        } else {
                            arithmetic(
                                op.strip_suffix('=').ok_or("unknown assignment")?,
                                find(env, n)?.value.clone(),
                                right,
                            )?
                        };
                        assign(env, n, value)?;
                    }
                    S::Expr(e) => {
                        self.expr(e, env)?;
                    }
                    S::Return(e) => {
                        return Ok(Some(match e {
                            Some(e) => self.expr(e, env)?,
                            None => V::Unit,
                        }))
                    }
                    S::If(c, a, b) => {
                        let which = if self.expr(c, env)?.boolean()? { a } else { b };
                        if let Some(v) = self.block(which, env)? {
                            return Ok(Some(v));
                        }
                    }
                    S::While(c, body) => {
                        while self.expr(c, env)?.boolean()? {
                            self.tick()?;
                            if let Some(v) = self.block(body, env)? {
                                return Ok(Some(v));
                            }
                        }
                    }
                    S::For(n, a, b, body) => {
                        let start = self.expr(a, env)?.integer()?;
                        let end = self.expr(b, env)?.integer()?;
                        for i in start..end {
                            self.tick()?;
                            env.push(HashMap::new());
                            bind(env, n, V::Int(i), false)?;
                            let r = self.block(body, env);
                            env.pop();
                            if let Some(v) = r? {
                                return Ok(Some(v));
                            }
                        }
                    }
                    _ => {
                        return Err("TERN-B0001: unsupported statement in scalar playground".into())
                    }
                }
            }
            Ok(None)
        })();
        env.pop();
        result
    }
}
fn prepare(src: &str) -> R<(Program, semantic::Analysis)> {
    if src.len() > MAX_SOURCE {
        return Err("TERN-B0004: source limit 16 KiB".into());
    }
    let p = syntax::parse(src).map_err(|e| e.to_string())?;
    if !p.imports.is_empty() {
        return Err("TERN-B0001: browser single-file preview has no module/import resolver".into());
    }
    if p.expr_count > MAX_EXPR
        || p.functions.len() > 64
        || p.functions.iter().any(|f| f.params.len() > 16)
        || p.records.len() > 64
    {
        return Err("TERN-B0004: program too large for preview".into());
    }
    let a = semantic::analyze(&p).map_err(|e| e.to_string())?;
    Ok((p, a))
}
fn scalar(ty: Ty) -> bool {
    matches!(ty, Ty::Int | Ty::Float | Ty::Bool | Ty::String | Ty::Unit)
}
fn validate_core(p: &Program, a: &semantic::Analysis) -> R<()> {
    if a.http
        || a.db
        || a.task
        || a.text
        || a.list
        || a.ui
        || a.api
        || a.fs_read
        || a.process_args
        || a.stdin_read
        || a.json_query
        || !p.records.is_empty()
        || a.expr.iter().any(|t| !scalar(*t))
        || a.funcs
            .values()
            .any(|f| !scalar(f.ret) || f.args.iter().any(|t| !scalar(*t)))
    {
        return Err(
            "TERN-B0001: this program requires features outside the offline scalar preview".into(),
        );
    }
    Ok(())
}
pub fn check(src: &str) -> R<String> {
    prepare(src)?;
    Ok("Check passed".into())
}
pub fn run(src: &str) -> R<String> {
    let (p, a) = prepare(src)?;
    validate_core(&p, &a)?;
    let mut engine = Engine {
        funcs: p.functions.iter().map(|f| (f.name.as_str(), f)).collect(),
        fuel: FUEL,
        output: String::new(),
        depth: 0,
    };
    let mut env = vec![HashMap::new()];
    if p.functions.iter().any(|f| f.name == "main") && p.entry.is_empty() {
        let f = engine.funcs["main"];
        engine.block(&f.body, &mut env)?;
    } else {
        engine.block(&p.entry, &mut env)?;
    }
    Ok(engine.output)
}
thread_local! {
    static INPUT:RefCell<Vec<u8>>=const{RefCell::new(Vec::new())};
    static RESULT:RefCell<Vec<u8>>=const{RefCell::new(Vec::new())};
}
// The host writes only into the exact current input buffer and copies
// results before calling another export. No host-supplied pointer is read.
#[no_mangle]
pub extern "C" fn reserve(n: u32) -> u32 {
    if n as usize > MAX_SOURCE {
        return 0;
    }
    INPUT.with(|v| {
        let mut v = v.borrow_mut();
        v.resize(n as usize, 0);
        v.as_mut_ptr() as usize as u32
    })
}
#[no_mangle]
pub extern "C" fn evaluate(mode: u32) -> u32 {
    let result = INPUT.with(|v| {
        let input = v.borrow();
        let src = std::str::from_utf8(&input).map_err(|_| "invalid UTF-8".to_string())?;
        match mode {
            0 => check(src),
            1 => run(src),
            _ => Err("invalid mode".into()),
        }
    });
    let (ok, text) = match result {
        Ok(t) => (1, t),
        Err(t) => (0, t),
    };
    RESULT.with(|v| *v.borrow_mut() = text.into_bytes());
    ok
}
#[no_mangle]
pub extern "C" fn result_ptr() -> u32 {
    RESULT.with(|v| v.borrow().as_ptr() as usize as u32)
}
#[no_mangle]
pub extern "C" fn result_len() -> u32 {
    RESULT.with(|v| v.borrow().len() as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hello() {
        assert_eq!(run("print(\"Hello, World!\")").unwrap(), "Hello, World!\n");
    }
    #[test]
    fn calculator() {
        assert_eq!(
            run("fn add(a,b)=a+b\nlet n=add(10,20)\nprint(\"Answer: {n}\")").unwrap(),
            "Answer: 30\n"
        );
    }
    #[test]
    fn control() {
        assert_eq!(run("var n=0\nwhile n<3 { n+=1 }\nprint(n)").unwrap(), "3\n");
    }
    #[test]
    fn fuel() {
        assert!(run("while true {}").unwrap_err().contains("work limit"));
    }
    #[test]
    fn overflow() {
        assert!(run("let n=9223372036854775807\nprint(n+1)").is_err());
    }
    #[test]
    fn rejected() {
        assert!(run("use std.http\nprint(1)").is_err());
        assert!(run("let x=[1,2]\nprint(x[0])").is_err());
    }
    #[test]
    fn owning_option_requires_non_scalar_runtime() {
        let src = "let x:Option<Text> = None()";
        assert!(check(src).is_ok());
        assert!(run(src).unwrap_err().contains("TERN-B0001"));
    }
    #[test]
    fn owning_result_requires_non_scalar_runtime() {
        let src = "let x:Result<Text,Int> = Err(1)";
        assert!(check(src).is_ok());
        assert!(run(src).unwrap_err().contains("TERN-B0001"));
    }
    #[test]
    fn recursive_owning_requires_non_scalar_runtime() {
        let src = "let x:Option<Result<Text,Int>> = Some(Err(1))";
        assert!(check(src).is_ok());
        assert!(run(src).unwrap_err().contains("TERN-B0001"));
    }
    #[test]
    fn owning_struct_requires_non_scalar_runtime() {
        let src = "own struct Box { value:Option<Text> }\nlet x=Box(value:None())";
        assert!(check(src).is_ok());
        assert!(run(src).unwrap_err().contains("TERN-B0001"));
    }
}
