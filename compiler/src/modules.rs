//! Project-local module loader with verified package source snapshots; no network.
use crate::{syntax::*, Error, Res};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};
type Exports = HashSet<String>;
fn diag(s: Span, m: impl Into<String>) -> Error {
    Error::at("TERN-E0401", s, m)
}
#[derive(Clone)]
struct Alias {
    path: String,
    exports: Exports,
    record_exports: HashMap<String, usize>,
}
struct Rewriter<'a> {
    namespace: &'a str,
    aliases: &'a HashMap<String, Alias>,
    locals: HashSet<String>,
    record_names: HashSet<String>,
    expr_offset: usize,
    record_ids: &'a [usize],
    source: usize,
}
impl Rewriter<'_> {
    fn span(&self, s: &mut Span) {
        s.source = self.source;
    }
    fn real_name(&self, n: &str) -> String {
        if self.namespace.is_empty() {
            n.into()
        } else {
            format!("{}::{n}", self.namespace)
        }
    }
    fn annotation(&self, t: &mut Option<Ty>, s: Span) -> Res<()> {
        if let Some(ty) = t {
            *ty = ty
                .remap_by(self.record_ids)
                .ok_or_else(|| diag(s, "unresolved nominal type reference"))?;
        }
        Ok(())
    }
    fn expr(&self, e: &mut Expr) -> Res<()> {
        e.id += self.expr_offset;
        self.span(&mut e.s);
        match &mut e.kind {
            ExprKind::Call(n, args) => {
                if let Some((alias, member)) = n.split_once('.') {
                    let a = self.aliases.get(alias).ok_or_else(|| {
                        diag(e.s, format!("module alias {alias} has not been imported"))
                    })?;
                    if !a.exports.contains(member) {
                        return Err(diag(e.s, format!("{} does not export {member}", a.path)));
                    }
                    *n = if a.path.starts_with("std.") {
                        format!("{}.{}", a.path, member)
                    } else {
                        format!("{}::{member}", a.path)
                    };
                } else if self.locals.contains(n) {
                    *n = self.real_name(n);
                } else if ![
                    "print", "len", "Some", "None", "Ok", "Err", "own", "move", "read", "write",
                    "assert",
                ]
                .contains(&n.as_str())
                {
                    return Err(Error::at(
                        "TERN-E0202",
                        e.s,
                        format!("unknown function {n}"),
                    ));
                }
                if (n == "std.ui.on_click" && args.len() == 2)
                    || (n == "std.ui.on_click_int" && args.len() == 3)
                    || (matches!(n.as_str(), "std.api.get" | "std.api.get_text") && args.len() == 3)
                    || (matches!(n.as_str(), "std.api.post" | "std.api.post_text")
                        && args.len() == 4)
                    || ([
                        "std.http.serve_route",
                        "std.http.serve_api",
                        "std.http.serve_json",
                        "std.http.serve_json_post",
                        "std.http.serve_json_text",
                        "std.http.serve_json_text_post",
                    ]
                    .contains(&n.as_str())
                        && args.len() == 4)
                {
                    let idx = if n == "std.ui.on_click" {
                        1
                    } else if matches!(n.as_str(), "std.api.post" | "std.api.post_text") {
                        3
                    } else {
                        2
                    };
                    let ExprKind::Name(f) = &mut args[idx].kind else {
                        return Err(diag(e.s, "callback requires a local function name"));
                    };
                    if !self.locals.contains(f) {
                        return Err(diag(e.s, "unknown local event handler"));
                    }
                    *f = self.real_name(f);
                }
                if n == "std.db.transaction" && (1..=3).contains(&args.len()) {
                    let cb = args.last_mut().unwrap();
                    let ExprKind::Name(f) = &mut cb.kind else {
                        return Err(diag(
                            cb.s,
                            "transaction callback requires local function name",
                        ));
                    };
                    if !self.locals.contains(f) {
                        return Err(diag(cb.s, "unknown transaction callback"));
                    }
                    *f = self.real_name(f);
                }
                if matches!(
                    n.as_str(),
                    "std.http.serve_routes"
                        | "std.http.serve_routes_auth"
                        | "std.http.serve_routes_tls"
                        | "std.http.serve_routes_tls_auth"
                        | "std.http.serve_routes_tls_users"
                ) {
                    for arg in args.iter_mut().skip(4).step_by(3) {
                        let ExprKind::Name(f) = &mut arg.kind else {
                            return Err(diag(arg.s, "route callback requires local function name"));
                        };
                        if !self.locals.contains(f) {
                            return Err(diag(arg.s, "unknown local route handler"));
                        }
                        *f = self.real_name(f);
                    }
                }
                if let Some((begin, stride)) = crate::async_check::group_shape(n) {
                    for arg in args.iter_mut().skip(begin).step_by(stride) {
                        let ExprKind::Name(f) = &mut arg.kind else {
                            return Err(diag(
                                e.s,
                                "task groups require local async function names",
                            ));
                        };
                        if !self.locals.contains(f) {
                            return Err(diag(e.s, "unknown local task function"));
                        }
                        *f = self.real_name(f);
                    }
                }
                for a in args {
                    self.expr(a)?;
                }
            }
            ExprKind::Record(n, args) => {
                if let Some((alias, member)) = n.split_once('.') {
                    let module = self.aliases.get(alias).ok_or_else(|| {
                        diag(e.s, format!("module alias {alias} has not been imported"))
                    })?;
                    if !module.record_exports.contains_key(member) {
                        return Err(diag(
                            e.s,
                            format!("{} does not export record {member}", module.path),
                        ));
                    }
                    *n = format!("{}::{member}", module.path);
                } else {
                    if !self.record_names.contains(n) {
                        return Err(diag(e.s, "unknown local record"));
                    }
                    *n = self.real_name(n);
                }
                for (_, e) in args {
                    self.expr(e)?;
                }
            }
            ExprKind::Unary(_, a) | ExprKind::Field(a, _) => self.expr(a)?,
            ExprKind::Binary(_, a, b) | ExprKind::Index(a, b) => {
                self.expr(a)?;
                self.expr(b)?;
            }
            ExprKind::Array(es) => {
                for e in es {
                    self.expr(e)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    fn stmts(&self, stmts: &mut [Stmt]) -> Res<()> {
        for st in stmts {
            self.span(&mut st.s);
            match &mut st.kind {
                StmtKind::Let(_, _, _, t, e) => {
                    self.annotation(t, st.s)?;
                    self.expr(e)?;
                }
                StmtKind::Unpack(_, e)
                | StmtKind::Assign(_, _, e)
                | StmtKind::Expr(e)
                | StmtKind::SetField(_, _, e) => self.expr(e)?,
                StmtKind::SetPlace(_, steps, e) => {
                    for step in steps {
                        if let PlaceStep::Index(i) = step {
                            self.expr(i)?
                        }
                    }
                    self.expr(e)?;
                }
                StmtKind::SetIndex(_, i, e) => {
                    self.expr(i)?;
                    self.expr(e)?;
                }
                StmtKind::Return(e) => {
                    if let Some(e) = e {
                        self.expr(e)?;
                    }
                }
                StmtKind::Await(e) => self.expr(e)?,
                StmtKind::AwaitRecv(_, _, t, e) => {
                    self.annotation(t, st.s)?;
                    self.expr(e)?;
                }
                StmtKind::Borrow(_, _, _, body) => self.stmts(body)?,
                StmtKind::Match(e, arms) => {
                    self.expr(e)?;
                    for a in arms {
                        self.span(&mut a.s);
                        self.stmts(&mut a.body)?;
                    }
                }
                StmtKind::If(e, a, b) => {
                    self.expr(e)?;
                    self.stmts(a)?;
                    self.stmts(b)?;
                }
                StmtKind::While(e, b) | StmtKind::ForEach(_, e, b) => {
                    self.expr(e)?;
                    self.stmts(b)?;
                }
                StmtKind::For(_, a, b, body) => {
                    self.expr(a)?;
                    self.expr(b)?;
                    self.stmts(body)?;
                }
            }
        }
        Ok(())
    }
}
#[derive(Debug, Clone)]
pub struct PackageSource {
    pub canonical_path: PathBuf,
    pub text: String,
}
struct Loader {
    root: PathBuf,
    packages: HashMap<String, PackageSource>,
    entry_text: Option<String>,
    program: Program,
    active: HashSet<PathBuf>,
    loaded: HashMap<String, (PathBuf, Exports)>,
    bytes: usize,
}
impl Loader {
    fn load_one(&mut self, path: PathBuf, namespace: &str, entry: bool) -> Res<Exports> {
        let canonical = fs::canonicalize(&path).map_err(|e| {
            diag(
                Span::default(),
                format!("cannot read module {}: {e}", path.display()),
            )
        })?;
        if !canonical.starts_with(&self.root) {
            return Err(diag(
                Span::default(),
                "module resolves outside project root",
            ));
        }
        if self
            .packages
            .iter()
            .any(|(n, p)| p.canonical_path == canonical && n != namespace)
        {
            return Err(diag(
                Span::default(),
                "locked package may only be imported by its declared dependency name",
            ));
        }
        if self.active.contains(&canonical) {
            return Err(diag(
                Span::default(),
                format!("cyclic import at {namespace}"),
            ));
        }
        if let Some((previous, ex)) = self.loaded.get(namespace) {
            if &canonical != previous {
                return Err(diag(Span::default(), "conflicting module name"));
            }
            return Ok(ex.clone());
        }
        if self.loaded.values().any(|(p, _)| p == &canonical) {
            return Err(diag(
                Span::default(),
                "same module file imported under multiple paths",
            ));
        }
        if self.active.len() >= 32 || self.program.sources.len() >= 64 {
            return Err(diag(Span::default(), "module depth/count limit exceeded"));
        }
        let metadata =
            fs::metadata(&canonical).map_err(|e| diag(Span::default(), e.to_string()))?;
        if !metadata.is_file() {
            return Err(diag(Span::default(), "module is not a regular file"));
        }
        let len = metadata.len();
        if len > 1_000_000 || self.bytes + len as usize > 2_000_000 {
            return Err(diag(Span::default(), "project source size limit exceeded"));
        }
        let package = self.packages.get(namespace);
        if package.is_some_and(|p| p.canonical_path != canonical) {
            return Err(diag(
                Span::default(),
                "package path changed after lock verification",
            ));
        }
        let src = if let Some(p) = package {
            p.text.clone()
        } else if entry {
            match self.entry_text.take() {
                Some(s) => s,
                None => fs::read_to_string(&canonical)
                    .map_err(|e| diag(Span::default(), e.to_string()))?,
            }
        } else {
            fs::read_to_string(&canonical).map_err(|e| diag(Span::default(), e.to_string()))?
        };
        if src.len() > 1_000_000 || self.bytes + src.len() > 2_000_000 {
            return Err(diag(Span::default(), "project source size limit exceeded"));
        }
        self.bytes += src.len();
        let rel = canonical
            .strip_prefix(&self.root)
            .unwrap()
            .to_string_lossy()
            .to_string();
        let source = self.program.sources.len();
        self.program.sources.push(rel.clone());
        let mut p = parse_project_module(&src).map_err(|mut e| {
            e.source = source;
            e.message = format!("{rel}: {}", e.message);
            e
        })?;
        if !entry && !p.entry.is_empty() {
            return Err(diag(
                p.entry[0].s,
                format!("module {namespace} cannot have top-level executable statements"),
            ));
        }
        self.active.insert(canonical.clone());
        let locals = p
            .functions
            .iter()
            .map(|f| f.name.clone())
            .collect::<HashSet<_>>();
        if [
            "print", "len", "Some", "None", "Ok", "Err", "own", "move", "read", "write", "assert",
        ]
        .iter()
        .any(|n| locals.contains(*n))
            || p.records.iter().any(|r| locals.contains(&r.name))
        {
            return Err(diag(
                Span::default(),
                "reserved function name or conflict with struct",
            ));
        }
        if !entry && locals.contains("main") {
            return Err(diag(Span::default(), "main is reserved for entry module"));
        }
        let mut exports = HashSet::new();
        for f in &p.functions {
            if f.public {
                if f.params.iter().any(|(_, t)| t.is_none()) || f.ret.is_none() {
                    return Err(diag(
                        f.s,
                        "public module functions require explicit argument and return types",
                    ));
                }
                exports.insert(f.name.clone());
            }
        }
        let mut aliases = HashMap::new();
        for use_ in &mut p.imports {
            use_.s.source = source;
            if self.packages.contains_key(namespace) && !use_.path.starts_with("std.") {
                return Err(diag(
                    use_.s,
                    "locked single-file packages may import supported std modules only",
                ));
            }
            if aliases.contains_key(&use_.alias) {
                return Err(diag(
                    use_.s,
                    format!("duplicate import alias {}", use_.alias),
                ));
            }
            let ex = match use_.path.as_str() {
                "std.collections" => [
                    "list", "floats", "bools", "clone", "len", "get", "try_get", "push", "set",
                    "pop", "try_pop", "clear", "live",
                ]
                .into_iter()
                .map(str::to_string)
                .collect(),
                "std.json" => [
                    "valid",
                    "exists",
                    "is_null",
                    "get_int",
                    "get_float",
                    "get_bool",
                    "get_text",
                    "size",
                    "quote",
                ]
                .into_iter()
                .map(str::to_owned)
                .collect(),
                "std.io" => ["arg_count", "arg", "read_stdin"]
                    .into_iter()
                    .map(str::to_owned)
                    .collect(),
                "std.fs" => ["read_text", "read_int_for"]
                    .into_iter()
                    .map(str::to_owned)
                    .collect(),
                "std.text" => [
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
                ]
                .into_iter()
                .map(str::to_string)
                .collect(),
                "std.task" => [
                    "run",
                    "run_for",
                    "run_int",
                    "run_for_int",
                    "sleep",
                    "send",
                    "recv",
                    "recv_for",
                    "send_for",
                ]
                .into_iter()
                .map(str::to_owned)
                .collect(),
                "std.db" => [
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
                ]
                .into_iter()
                .map(str::to_owned)
                .collect(),
                "std.http" => [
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
                ]
                .into_iter()
                .map(str::to_owned)
                .collect(),
                "std.api" => ["get", "post", "get_text", "post_text", "cancel"]
                    .into_iter()
                    .map(str::to_owned)
                    .collect(),
                "std.ui" => [
                    "set_text",
                    "set_classes",
                    "set_int",
                    "get_int",
                    "on_click",
                    "on_click_int",
                    "remove",
                    "create",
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
                ]
                .into_iter()
                .map(str::to_owned)
                .collect(),
                "std.math" => ["sqrt", "abs", "min", "max"]
                    .into_iter()
                    .map(str::to_owned)
                    .collect(),
                p if p.starts_with("std.") => {
                    return Err(diag(use_.s, format!("unsupported standard module {p}")))
                }
                p => {
                    let file = if let Some(pkg) = self.packages.get(p) {
                        pkg.canonical_path.clone()
                    } else {
                        if p.split('.')
                            .next()
                            .is_some_and(|n| self.packages.contains_key(n))
                        {
                            return Err(diag(use_.s, "package submodules are not supported"));
                        }
                        self.root.join(p.replace('.', "/")).with_extension("tern")
                    };
                    self.load_one(file, p, false)?
                }
            };
            self.program
                .dependencies
                .push((rel.clone(), use_.path.clone()));
            let prefix = format!("{}::", use_.path);
            let record_exports = self
                .program
                .records
                .iter()
                .filter_map(|r| {
                    if !r.public {
                        return None;
                    }
                    r.name
                        .strip_prefix(&prefix)
                        .filter(|member| !member.contains("::"))
                        .map(|member| (member.to_owned(), r.id))
                })
                .collect();
            aliases.insert(
                use_.alias.clone(),
                Alias {
                    path: use_.path.clone(),
                    exports: ex,
                    record_exports,
                },
            );
        }
        let expr_offset = self.program.expr_count;
        let record_offset = self.program.records.len();
        if record_offset + p.records.len() > 1024 {
            return Err(diag(
                Span::default(),
                "program exceeds 1024 nominal records across modules",
            ));
        }
        let mut record_ids = (0..p.records.len())
            .map(|id| id + record_offset)
            .collect::<Vec<_>>();
        for reference in &p.record_imports {
            let mut span = reference.s;
            span.source = source;
            let module = aliases.get(&reference.alias).ok_or_else(|| {
                diag(
                    span,
                    format!("module alias {} has not been imported", reference.alias),
                )
            })?;
            let id = *module.record_exports.get(&reference.name).ok_or_else(|| {
                diag(
                    span,
                    format!("{} does not export record {}", module.path, reference.name),
                )
            })?;
            if reference.id != record_ids.len() || id >= record_offset {
                return Err(diag(span, "invalid nominal type mapping"));
            }
            record_ids.push(id);
        }
        let rw = Rewriter {
            namespace,
            aliases: &aliases,
            locals,
            record_names: p.records.iter().map(|x| x.name.clone()).collect(),
            expr_offset,
            record_ids: &record_ids,
            source,
        };
        for r in &mut p.records {
            r.id += record_offset;
            for (_, t) in &mut r.fields {
                *t = t
                    .remap_by(&record_ids)
                    .ok_or_else(|| diag(r.s, "unresolved nominal field type"))?;
            }
            rw.span(&mut r.s);
            r.name = rw.real_name(&r.name);
        }
        for f in &mut p.functions {
            rw.span(&mut f.s);
            f.name = rw.real_name(&f.name);
            for (_, t) in &mut f.params {
                rw.annotation(t, f.s)?;
            }
            rw.annotation(&mut f.ret, f.s)?;
            rw.stmts(&mut f.body)?;
        }
        rw.stmts(&mut p.entry)?;
        self.program.expr_count += p.expr_count;
        self.program.records.append(&mut p.records);
        self.program.functions.append(&mut p.functions);
        if entry {
            self.program.entry = p.entry;
            self.program.imports = p.imports;
        }
        self.active.remove(&canonical);
        self.loaded
            .insert(namespace.into(), (canonical, exports.clone()));
        Ok(exports)
    }
}
pub fn load(file: &Path) -> Res<Program> {
    load_project(file, HashMap::new(), None)
}
pub fn load_project(
    file: &Path,
    packages: HashMap<String, PackageSource>,
    entry_text: Option<String>,
) -> Res<Program> {
    let entry = fs::canonicalize(file).map_err(|e| diag(Span::default(), e.to_string()))?;
    let root = entry
        .parent()
        .ok_or_else(|| diag(Span::default(), "missing project root"))?
        .to_path_buf();
    let mut l = Loader {
        root,
        packages,
        entry_text,
        program: Program {
            imports: vec![],
            sources: vec![],
            dependencies: vec![],
            records: vec![],
            record_imports: vec![],
            functions: vec![],
            entry: vec![],
            expr_count: 0,
        },
        active: HashSet::new(),
        loaded: HashMap::new(),
        bytes: 0,
    };
    l.load_one(entry, "", true)?;
    Ok(l.program)
}
