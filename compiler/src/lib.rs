pub mod codegen;
#[cfg(all(not(windows), not(target_arch = "wasm32")))]
pub mod llvm;
pub mod semantic;
pub mod syntax;
use std::fmt;
#[derive(Debug, Clone)]
pub struct Error {
    pub source: usize,
    pub code: &'static str,
    pub line: usize,
    pub column: usize,
    pub message: String,
}
impl Error {
    pub fn at(code: &'static str, s: syntax::Span, msg: impl Into<String>) -> Self {
        Self {
            code,
            source: s.source,
            line: s.line,
            column: s.col,
            message: msg.into(),
        }
    }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}: {}: {}",
            self.line, self.column, self.code, self.message
        )
    }
}
impl std::error::Error for Error {}
pub type Res<T> = Result<T, Error>;
pub fn json_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
pub mod introspection;

pub mod async_check;
pub mod effects;
pub mod formatter;
pub mod lint;
pub mod modules;
pub mod ownership;

pub mod resource_ir;

pub mod contracts;

pub mod client_api;

pub mod layout;

pub mod wire;

pub mod affine_mir;

pub mod affine_option_flow;

pub mod affine_shape;

pub mod affine_record;
