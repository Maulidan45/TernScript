//! Minimal local Language Server Protocol over stdio. Full-sync document buffers,
//! bounded JSON-RPC messages, compiler diagnostics, hover, completion, formatting.
use crate::{manifest::Manifest, packages};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, BufRead, Write},
    path::{Path, PathBuf},
};
use tern_compiler::{
    effects, formatter, modules, semantic,
    syntax::{self, *},
    Error,
};

const MAX_MESSAGE: usize = 2_000_000;
const MAX_DOCS: usize = 32;
fn frame<R: BufRead>(r: &mut R) -> io::Result<Option<Vec<u8>>> {
    let mut len = None;
    let mut headers = 0usize;
    loop {
        let mut line = String::new();
        // Bound the header itself, rather than allowing an unbounded read_line.
        let n = std::io::Read::take(&mut *r, 8193).read_line(&mut line)?;
        if n == 0 {
            return if headers == 0 {
                Ok(None)
            } else {
                Err(io::Error::other("truncated LSP headers"))
            };
        }
        headers += n;
        if headers > 8192 || !line.ends_with('\n') {
            return Err(io::Error::other("LSP header too large"));
        }
        let line = line.trim_end_matches(['\r', '\n']);
        if line.is_empty() {
            break;
        }
        let (k, v) = line
            .split_once(':')
            .ok_or_else(|| io::Error::other("malformed LSP header"))?;
        if k.eq_ignore_ascii_case("Content-Length") {
            if len.is_some() {
                return Err(io::Error::other("duplicate Content-Length"));
            }
            len = Some(v.trim().parse::<usize>().map_err(io::Error::other)?);
        }
    }
    let n = len
        .filter(|n| *n > 0 && *n <= MAX_MESSAGE)
        .ok_or_else(|| io::Error::other("invalid Content-Length"))?;
    let mut body = vec![0; n];
    r.read_exact(&mut body)?;
    Ok(Some(body))
}
fn send(w: &mut impl Write, v: Value) -> io::Result<()> {
    let body = serde_json::to_vec(&v).map_err(io::Error::other)?;
    write!(w, "Content-Length: {}\r\n\r\n", body.len())?;
    w.write_all(&body)?;
    w.flush()
}
fn response(w: &mut impl Write, id: &Value, result: Value) -> io::Result<()> {
    send(w, json!({"jsonrpc":"2.0","id":id,"result":result}))
}
fn error(w: &mut impl Write, id: &Value, code: i64, msg: &str) -> io::Result<()> {
    send(
        w,
        json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":msg}}),
    )
}
fn file_uri(uri: &str) -> Option<PathBuf> {
    let s = uri.strip_prefix("file://")?;
    let s = if s.starts_with('/') {
        s
    } else {
        s.strip_prefix("localhost")?
    };
    if !s.starts_with('/') || s.contains(['?', '#']) {
        return None;
    }
    let mut bytes = Vec::new();
    let mut it = s.bytes();
    while let Some(b) = it.next() {
        if b == b'%' {
            let a = (it.next()? as char).to_digit(16)?;
            let c = (it.next()? as char).to_digit(16)?;
            bytes.push((a * 16 + c) as u8);
        } else {
            bytes.push(b);
        }
    }
    if bytes.contains(&0) {
        return None;
    }
    let s = String::from_utf8(bytes).ok()?;
    #[cfg(windows)]
    let s = if s.as_bytes().get(2) == Some(&b':') {
        s[1..].to_owned()
    } else {
        s
    };
    let p = PathBuf::from(s);
    if p.is_absolute() {
        Some(p)
    } else {
        None
    }
}
fn canonical_for(path: &Path) -> Option<PathBuf> {
    if let Ok(p) = std::fs::canonicalize(path) {
        return Some(p);
    }
    let parent = std::fs::canonicalize(path.parent()?).ok()?;
    Some(parent.join(path.file_name()?))
}
fn pos(line: u64, ch: u64) -> Value {
    json!({"line":line,"character":ch})
}
fn end_pos(text: &str) -> Value {
    let line = text.bytes().filter(|b| *b == b'\n').count() as u64;
    let tail = text.rsplit('\n').next().unwrap_or("");
    pos(line, tail.encode_utf16().count() as u64)
}
fn range(text: &str, s: Span) -> Value {
    let line = s.line.saturating_sub(1);
    let l = text.split('\n').nth(line).unwrap_or("");
    let col = l
        .chars()
        .take(s.col.saturating_sub(1))
        .map(char::len_utf16)
        .sum::<usize>();
    let width = l
        .chars()
        .nth(s.col.saturating_sub(1))
        .map(char::len_utf16)
        .unwrap_or(0);
    let next = l.encode_utf16().count().min(col + width);
    json!({"start":pos(line as u64,col as u64),"end":pos(line as u64,next as u64)})
}
fn err_range(text: &str, e: &Error) -> Value {
    if e.source != 0 {
        return json!({"start":pos(0,0),"end":pos(0,0)});
    }
    range(
        text,
        Span {
            line: e.line,
            col: e.column,
            ..Default::default()
        },
    )
}
fn offset(text: &str, p: &Value) -> Option<usize> {
    let line = usize::try_from(p.get("line")?.as_u64()?).ok()?;
    let ch = usize::try_from(p.get("character")?.as_u64()?).ok()?;
    let mut n = 0;
    let mut lines = text.split_inclusive('\n');
    for _ in 0..line {
        n += lines.next()?.len();
    }
    let l = lines.next().unwrap_or("");
    let l = l.strip_suffix('\n').unwrap_or(l);
    let l = l.strip_suffix('\r').unwrap_or(l);
    let mut units = 0;
    for (i, c) in l.char_indices() {
        if units == ch {
            return Some(n + i);
        }
        units += c.len_utf16();
        if units > ch {
            return None;
        }
    }
    if units == ch {
        Some(n + l.len())
    } else {
        None
    }
}
fn word_at(text: &str, at: usize) -> (usize, &str) {
    let id = |c: char| c == '_' || c.is_alphanumeric();
    let mut start = at;
    let mut end = at;
    for (i, c) in text[..at].char_indices().rev() {
        if !id(c) {
            break;
        }
        start = i;
    }
    for (i, c) in text[at..].char_indices() {
        if !id(c) {
            break;
        }
        end = at + i + c.len_utf8();
    }
    (start, &text[start..end])
}
struct Typed {
    program: Program,
    analysis: semantic::Analysis,
}
struct Doc {
    text: String,
    version: i64,
    path: PathBuf,
    typed: Option<Typed>,
}
fn compile(doc: &Doc) -> Result<Typed, (Error, Option<String>)> {
    let fail = |e| (e, None);
    let (program, manifest) = if doc.path.is_file() {
        let m = Manifest::load(&doc.path).map_err(fail)?;
        let root = packages::root_for(&doc.path)
            .map_err(|s| fail(Error::at("TERN-E0404", Span::default(), s)))?;
        let deps = packages::locked(&root, &m)
            .map_err(|s| fail(Error::at("TERN-E0404", Span::default(), s)))?;
        (
            modules::load_project(&doc.path, deps, Some(doc.text.clone())).map_err(fail)?,
            m,
        )
    } else {
        let p = syntax::parse(&doc.text).map_err(fail)?;
        if !p.imports.is_empty() {
            return Err(fail(Error::at(
                "TERN-E0502",
                Span::default(),
                "save source file before resolving imports",
            )));
        }
        (p, Manifest::default())
    };
    let mut analysis = semantic::analyze(&program).map_err(|e| {
        let src = if e.source == 0 {
            None
        } else {
            program.sources.get(e.source).cloned()
        };
        (e, src)
    })?;
    let report = effects::analyze(&program);
    manifest.verify(&report).map_err(fail)?;
    if analysis.api {
        let root = packages::root_for(&doc.path)
            .map_err(|s| fail(Error::at("TERN-E0404", Span::default(), s)))?;
        crate::api_bind::bind(&root, &manifest, &program, &mut analysis).map_err(fail)?;
    }
    if (analysis.ui || analysis.api)
        && (analysis.http
            || analysis.db
            || analysis.task
            || analysis.fs_read
            || analysis.process_args
            || analysis.stdin_read)
    {
        return Err(fail(Error::at(
            "TERN-E0402",
            Span::default(),
            "program mixes native-only and Wasm-only capabilities",
        )));
    }
    Ok(Typed { program, analysis })
}
fn publish(w: &mut impl Write, uri: &str, doc: &mut Doc) -> io::Result<()> {
    let diags = match compile(doc) {
        Ok(typed) => {
            doc.typed = Some(typed);
            vec![]
        }
        Err((e, src)) => {
            doc.typed = None;
            let message = if let Some(src) = src {
                format!("{src}: {}", e.message)
            } else {
                e.message.clone()
            };
            vec![
                json!({"range":err_range(&doc.text,&e),"severity":1,"code":e.code,"source":"ternscript","message":message}),
            ]
        }
    };
    send(
        w,
        json!({"jsonrpc":"2.0","method":"textDocument/publishDiagnostics","params":{"uri":uri,"version":doc.version,"diagnostics":diags}}),
    )
}
fn signature(n: &str, sig: &semantic::Sig) -> String {
    format!(
        "fn {}({}) -> {}",
        n,
        sig.args
            .iter()
            .map(|t| t.name())
            .collect::<Vec<_>>()
            .join(", "),
        sig.ret.name()
    )
}
const KEYWORDS: &[&str] = &[
    "fn", "let", "var", "const", "return", "if", "else", "while", "for", "in", "struct", "pub",
    "use", "as", "match", "borrow", "mut", "async", "await", "true", "false",
];
const BUILTINS: &[&str] = &[
    "print", "assert", "len", "own", "move", "read", "write", "Some", "None", "Ok", "Err",
];
fn standard(path: &str) -> &'static [&'static str] {
    match path {
        "std.collections" => &[
            "list", "floats", "bools", "clone", "len", "get", "try_get", "set", "push", "pop",
            "try_pop", "clear", "live",
        ],
        "std.json" => &[
            "valid",
            "exists",
            "is_null",
            "get_int",
            "get_float",
            "get_bool",
            "get_text",
            "size",
            "quote",
        ],
        "std.io" => &["arg_count", "arg", "read_stdin"],
        "std.fs" => &["read_text", "read_int_for"],
        "std.text" => &[
            "new",
            "from_int",
            "from_bool",
            "parse_int",
            "parse_float",
            "parse_bool",
            "trim",
            "clone",
            "bytes",
            "chars",
            "equals",
            "append",
            "print",
            "live",
            "contains",
            "find",
            "slice",
            "concat",
            "append_text",
            "replace",
        ],
        "std.math" => &["sqrt", "abs", "min", "max"],
        "std.http" => &[
            "serve",
            "serve_route",
            "serve_api",
            "serve_json",
            "serve_json_post",
            "serve_json_text",
            "serve_json_text_post",
            "serve_routes",
            "serve_routes_auth",
            "serve_routes_tls",
            "serve_routes_tls_auth",
            "serve_routes_tls_users",
            "response",
            "json",
            "json_int",
            "json_object_int",
        ],
        "std.task" => &[
            "run",
            "run_for",
            "run_int",
            "run_for_int",
            "sleep",
            "send",
            "recv",
            "recv_for",
            "send_for",
        ],
        "std.db" => &[
            "exec",
            "bind_int",
            "bind_text",
            "bind_text_owned",
            "transaction",
            "bind_int_text",
            "query_text",
            "query_text_int",
            "query_text_owned",
            "query",
            "query_int",
            "open_store",
            "pg_open",
            "pg_query",
            "pg_query_int",
            "pg_exec",
            "pg_bind_int",
            "pg_bind_text_owned",
            "pg_bind_int_text",
            "pg_query_text",
            "pg_query_text_int",
            "pg_query_text_owned",
            "firestore_cloud_open",
            "firestore_cloud_get_int",
            "firestore_cloud_try_get_int",
            "firestore_cloud_exists",
            "firestore_cloud_insert_int",
            "firestore_cloud_get_bool",
            "firestore_cloud_insert_bool",
            "firestore_cloud_update_int",
            "firestore_cloud_delete_int",
            "firestore_cloud_update_bool",
            "firestore_cloud_delete_bool",
            "firestore_open",
            "firestore_get_int",
            "firestore_try_get_int",
            "firestore_exists",
            "firestore_insert_int",
            "firestore_get_bool",
            "firestore_insert_bool",
            "firestore_update_int",
            "firestore_delete_int",
            "firestore_update_bool",
            "firestore_delete_bool",
            "mongo_open",
            "mongo_get_int",
            "mongo_exists",
            "mongo_insert_int",
            "mongo_get_bool",
            "mongo_insert_bool",
            "mongo_update_int",
            "mongo_delete_int",
            "mongo_update_bool",
            "mongo_delete_bool",
            "maria_open",
            "maria_query",
            "maria_query_int",
            "maria_exec",
            "maria_bind_int",
            "redis_open",
            "redis_set_int",
            "redis_get_int",
            "redis_exists",
            "migrate",
            "version",
            "bind2_int",
            "query2_int",
        ],
        "std.api" => &["get", "post", "get_text", "post_text", "cancel"],
        "std.ui" => &[
            "create",
            "set_classes",
            "set_text",
            "set_int",
            "get_int",
            "on_click",
            "on_click_int",
            "remove",
            "state_int",
            "read_state",
            "set_state",
            "bind_int",
            "input",
            "input_int",
            "input_text",
            "read_text",
            "set_text_owned",
            "enabled",
        ],
        _ => &[],
    }
}
fn import_hints(text: &str) -> Vec<(String, String)> {
    let Ok(tokens) = syntax::lex(text) else {
        return vec![];
    };
    let mut imports = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if !matches!(&tokens[i].k,Token::Id(x) if x=="use") {
            i += 1;
            continue;
        }
        i += 1;
        let mut path = Vec::new();
        while let Some(Tok {
            k: Token::Id(n), ..
        }) = tokens.get(i)
        {
            path.push(n.clone());
            i += 1;
            if matches!(tokens.get(i).map(|t|&t.k),Some(Token::Sym(x)) if x==".") {
                i += 1;
            } else {
                break;
            }
        }
        if path.is_empty() {
            continue;
        }
        let mut alias = path.last().unwrap().clone();
        if matches!(tokens.get(i).map(|t|&t.k),Some(Token::Id(n)) if n=="as") {
            i += 1;
            if let Some(Tok {
                k: Token::Id(n), ..
            }) = tokens.get(i)
            {
                alias = n.clone();
                i += 1;
            }
        }
        imports.push((path.join("."), alias));
    }
    imports
}
fn completion(doc: &Doc, p: &Value) -> Value {
    let mut items = BTreeMap::<String, Value>::new();
    let at = offset(&doc.text, p).unwrap_or(0);
    let (start, _) = word_at(&doc.text, at);
    let alias = doc.text[..start]
        .strip_suffix('.')
        .map(|s| word_at(s, s.len()).1);
    if alias.is_none() {
        for w in KEYWORDS {
            items.insert((*w).into(), json!({"label":w,"kind":14}));
        }
        for w in BUILTINS {
            items.insert((*w).into(), json!({"label":w,"kind":3}));
        }
        for w in [
            "Int", "Float", "Bool", "String", "Unit", "Array", "Option", "Result", "Owned",
            "Response",
        ] {
            items.insert(w.into(), json!({"label":w,"kind":7}));
        }
    }
    if let Some(t) = &doc.typed {
        if alias.is_none() {
            for f in t.program.functions.iter().filter(|f| f.s.source == 0) {
                if let Some(sig) = t.analysis.funcs.get(&f.name) {
                    items.insert(
                        f.name.clone(),
                        json!({"label":f.name,"kind":3,"detail":signature(&f.name,sig)}),
                    );
                }
            }
            for r in t.program.records.iter().filter(|r| r.s.source == 0) {
                items.insert(r.name.clone(), json!({"label":r.name,"kind":22}));
            }
        }
        for import in &t.program.imports {
            if alias.is_some_and(|a| a != import.alias) {
                continue;
            }
            for method in standard(&import.path) {
                let label = if alias.is_some() {
                    method.to_string()
                } else {
                    format!("{}.{}", import.alias, method)
                };
                items.insert(
                    label.clone(),
                    json!({"label":label,"kind":3,"detail":import.path}),
                );
            }
            let prefix = format!("{}::", import.path);
            for f in t
                .program
                .functions
                .iter()
                .filter(|f| f.public && f.name.starts_with(&prefix))
            {
                if let Some(sig) = t.analysis.funcs.get(&f.name) {
                    let short = f.name.strip_prefix(&prefix).unwrap();
                    let label = if alias.is_some() {
                        short.into()
                    } else {
                        format!("{}.{}", import.alias, short)
                    };
                    items.insert(
                        label.clone(),
                        json!({"label":label,"kind":3,"detail":signature(short,sig)}),
                    );
                }
            }
        }
    }
    if doc.typed.is_none() {
        for (path, name) in import_hints(&doc.text) {
            if alias.is_some_and(|a| a != name) {
                continue;
            }
            for method in standard(&path) {
                let label = if alias.is_some() {
                    method.to_string()
                } else {
                    format!("{name}.{method}")
                };
                items.insert(label.clone(), json!({"label":label,"kind":3,"detail":path}));
            }
        }
    }
    json!({"isIncomplete":false,"items":items.into_values().collect::<Vec<_>>()})
}
fn expr_type(e: &Expr, at: usize, a: &semantic::Analysis) -> Option<Ty> {
    if e.s.source != 0 {
        return None;
    }
    let nested = match &e.kind {
        ExprKind::Unary(_, x) | ExprKind::Field(x, _) => expr_type(x, at, a),
        ExprKind::Binary(_, x, y) | ExprKind::Index(x, y) => {
            expr_type(x, at, a).or_else(|| expr_type(y, at, a))
        }
        ExprKind::Array(v) | ExprKind::Call(_, v) => v.iter().find_map(|x| expr_type(x, at, a)),
        ExprKind::Record(_, v) => v.iter().find_map(|(_, x)| expr_type(x, at, a)),
        _ => None,
    };
    nested.or_else(|| {
        if e.s.offset == at {
            a.expr.get(e.id).copied()
        } else {
            None
        }
    })
}
fn stmt_type(b: &[Stmt], at: usize, a: &semantic::Analysis) -> Option<Ty> {
    b.iter().find_map(|s| match &s.kind {
        StmtKind::Let(_, _, _, _, e)
        | StmtKind::Unpack(_, e)
        | StmtKind::Assign(_, _, e)
        | StmtKind::SetField(_, _, e)
        | StmtKind::Expr(e)
        | StmtKind::Await(e)
        | StmtKind::AwaitRecv(_, _, _, e) => expr_type(e, at, a),
        StmtKind::SetPlace(_, steps, e) => steps
            .iter()
            .find_map(|step| {
                if let tern_compiler::syntax::PlaceStep::Index(i) = step {
                    expr_type(i, at, a)
                } else {
                    None
                }
            })
            .or_else(|| expr_type(e, at, a)),
        StmtKind::SetIndex(_, i, e) => expr_type(i, at, a).or_else(|| expr_type(e, at, a)),
        StmtKind::Return(e) => e.as_ref().and_then(|e| expr_type(e, at, a)),
        StmtKind::If(e, x, y) => expr_type(e, at, a)
            .or_else(|| stmt_type(x, at, a))
            .or_else(|| stmt_type(y, at, a)),
        StmtKind::Match(e, arms) => {
            expr_type(e, at, a).or_else(|| arms.iter().find_map(|r| stmt_type(&r.body, at, a)))
        }
        StmtKind::Borrow(_, _, _, body) => stmt_type(body, at, a),
        StmtKind::While(e, body) | StmtKind::ForEach(_, e, body) => {
            expr_type(e, at, a).or_else(|| stmt_type(body, at, a))
        }
        StmtKind::For(_, x, y, body) => expr_type(x, at, a)
            .or_else(|| expr_type(y, at, a))
            .or_else(|| stmt_type(body, at, a)),
    })
}
fn hover(doc: &Doc, p: &Value) -> Value {
    let Some(at) = offset(&doc.text, p) else {
        return Value::Null;
    };
    let (start, word) = word_at(&doc.text, at);
    let Some(t) = &doc.typed else {
        return Value::Null;
    };
    let qualified = doc.text[..start].strip_suffix('.').and_then(|s| {
        let alias = word_at(s, s.len()).1;
        t.program
            .imports
            .iter()
            .find(|i| i.alias == alias)
            .map(|i| format!("{}::{word}", i.path))
    });
    let sig = qualified
        .as_ref()
        .and_then(|n| t.analysis.funcs.get(n))
        .or_else(|| t.analysis.funcs.get(word));
    if let Some(s) = sig {
        return json!({"contents":{"kind":"plaintext","value":signature(word,s)}});
    }
    let ty = stmt_type(&t.program.entry, start, &t.analysis).or_else(|| {
        t.program
            .functions
            .iter()
            .filter(|f| f.s.source == 0)
            .find_map(|f| stmt_type(&f.body, start, &t.analysis))
    });
    if let Some(ty) = ty {
        json!({"contents":{"kind":"plaintext","value":ty.name()}})
    } else {
        Value::Null
    }
}
fn document_symbols(doc: &Doc) -> Value {
    let Some(t) = &doc.typed else {
        return json!([]);
    };
    let mut symbols = Vec::new();
    for f in &t.program.functions {
        if f.s.source == 0 {
            let r = range(&doc.text, f.s);
            symbols.push(json!({"name":f.name,"kind":12,"range":r,"selectionRange":r}));
        }
    }
    for r in &t.program.records {
        if r.s.source == 0 {
            let pos = range(&doc.text, r.s);
            symbols.push(json!({"name":r.name,"kind":23,"range":pos,"selectionRange":pos}));
        }
    }
    json!(symbols)
}
fn format_doc(doc: &Doc) -> Value {
    match formatter::format(&doc.text) {
        Ok(s) if s != doc.text => {
            json!([{"range":{"start":pos(0,0),"end":end_pos(&doc.text)},"newText":s}])
        }
        _ => json!([]),
    }
}
pub fn run() -> io::Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let (mut r, mut w) = (stdin.lock(), stdout.lock());
    let mut docs = BTreeMap::<String, Doc>::new();
    let mut roots = BTreeSet::new();
    let mut shutting = false;
    while let Some(bytes) = frame(&mut r)? {
        let msg: Value = match serde_json::from_slice(&bytes) {
            Ok(v) => v,
            Err(_) => {
                error(&mut w, &Value::Null, -32700, "Parse error")?;
                continue;
            }
        };
        let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
        let id = msg.get("id");
        let params = msg.get("params").unwrap_or(&Value::Null);
        if method == "exit" {
            return Ok(());
        }
        if shutting {
            if let Some(id) = id {
                error(&mut w, id, -32600, "server is shutting down")?;
            }
            continue;
        }
        match method {
            "initialize" => {
                if let Some(uri) = params.get("rootUri").and_then(Value::as_str) {
                    if let Some(p) = file_uri(uri).and_then(|p| std::fs::canonicalize(p).ok()) {
                        roots.insert(p);
                    }
                }
                if let Some(folders) = params.get("workspaceFolders").and_then(Value::as_array) {
                    for f in folders {
                        if let Some(p) = f
                            .get("uri")
                            .and_then(Value::as_str)
                            .and_then(file_uri)
                            .and_then(|p| std::fs::canonicalize(p).ok())
                        {
                            roots.insert(p);
                        }
                    }
                }
                if let Some(id) = id {
                    response(
                        &mut w,
                        id,
                        json!({"capabilities":{"textDocumentSync":{"openClose":true,"change":1},"completionProvider":{"triggerCharacters":["."]},"hoverProvider":true,"documentSymbolProvider":true,"documentFormattingProvider":true},"serverInfo":{"name":"TernScript LSP","version":env!("CARGO_PKG_VERSION")}}),
                    )?;
                }
            }
            "shutdown" => {
                shutting = true;
                if let Some(id) = id {
                    response(&mut w, id, Value::Null)?;
                }
            }
            "textDocument/didOpen" => {
                let d = &params["textDocument"];
                if let (Some(uri), Some(text)) = (d["uri"].as_str(), d["text"].as_str()) {
                    if docs.len() >= MAX_DOCS && !docs.contains_key(uri) {
                        continue;
                    }
                    if text.len() > 1_000_000 {
                        continue;
                    }
                    if let Some(path) = file_uri(uri).and_then(|p| canonical_for(&p)) {
                        if path.extension().is_none_or(|s| s != "tern")
                            || (!roots.is_empty()
                                && !roots.iter().any(|root| path.starts_with(root)))
                        {
                            continue;
                        }
                        let mut doc = Doc {
                            text: text.into(),
                            version: d["version"].as_i64().unwrap_or(0),
                            path,
                            typed: None,
                        };
                        publish(&mut w, uri, &mut doc)?;
                        docs.insert(uri.into(), doc);
                    }
                }
            }
            "textDocument/didChange" => {
                let d = &params["textDocument"];
                if let (Some(uri), Some(changes)) =
                    (d["uri"].as_str(), params["contentChanges"].as_array())
                {
                    if let Some(doc) = docs.get_mut(uri) {
                        let version = d["version"]
                            .as_i64()
                            .unwrap_or(doc.version.saturating_add(1));
                        // Full document sync only, as advertised; never apply partial ranges.
                        if version > doc.version
                            && changes.len() == 1
                            && changes[0].get("range").is_none()
                        {
                            if let Some(text) =
                                changes[0]["text"].as_str().filter(|t| t.len() <= 1_000_000)
                            {
                                doc.text = text.into();
                                doc.version = version;
                                publish(&mut w, uri, doc)?;
                            }
                        }
                    }
                }
            }
            "textDocument/didClose" => {
                if let Some(uri) = params["textDocument"]["uri"].as_str() {
                    docs.remove(uri);
                    send(
                        &mut w,
                        json!({"jsonrpc":"2.0","method":"textDocument/publishDiagnostics","params":{"uri":uri,"diagnostics":[]}}),
                    )?;
                }
            }
            "textDocument/completion"
            | "textDocument/hover"
            | "textDocument/documentSymbol"
            | "textDocument/formatting" => {
                if let Some(id) = id {
                    let doc = params["textDocument"]["uri"]
                        .as_str()
                        .and_then(|uri| docs.get(uri));
                    let result = match (method, doc) {
                        ("textDocument/completion", Some(d)) => completion(d, &params["position"]),
                        ("textDocument/hover", Some(d)) => hover(d, &params["position"]),
                        ("textDocument/documentSymbol", Some(d)) => document_symbols(d),
                        ("textDocument/formatting", Some(d)) => format_doc(d),
                        _ => Value::Null,
                    };
                    response(&mut w, id, result)?;
                }
            }
            _ => {
                if let Some(id) = id {
                    error(&mut w, id, -32601, "Method not found")?;
                }
            }
        }
    }
    Ok(())
}
