//! Conservative, transitive effects for the implemented standard-library capabilities.
//! Every declared function is considered when determining required manifest grants.
use crate::{json_string as q, syntax::*};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
const HTTP: u64 = 1;
const DB: u64 = 2;
const UI: u64 = 4;
const TASK: u64 = 8;
const TIMER: u64 = 16;
const CHANNEL: u64 = 32;
const HEAP: u64 = 64;
const STORE: u64 = 128;
const API: u64 = 256;
const TXN: u64 = 512;
const STORE_ADMIN: u64 = 1024;
const AUTH: u64 = 2048;
const TLS: u64 = 4096;
const LIST: u64 = 8192;
const FS_READ: u64 = 16384;
const PROCESS_ARGS: u64 = 32768;
const STDIN_READ: u64 = 65536;
const PG: u64 = 131072;
const REDIS: u64 = 262144;
const PG_WRITE: u64 = 524288;
const MARIA: u64 = 1048576;
const MARIA_WRITE: u64 = 2097152;
const MONGO: u64 = 4194304;
const MONGO_WRITE: u64 = 8388608;
const FIRESTORE: u64 = 16777216;
const FIRESTORE_WRITE: u64 = 33554432;
const FIRESTORE_CLOUD: u64 = 67108864;
const FIRESTORE_CLOUD_WRITE: u64 = 134217728;
const MONGO_DELETE: u64 = 268435456;
const FIRESTORE_DELETE: u64 = 536870912;
const FIRESTORE_CLOUD_DELETE: u64 = 1073741824;
const FIRESTORE_FAIL_STOP: u64 = 1 << 31;
const INPUT: u64 = FS_READ | PROCESS_ARGS | STDIN_READ;
// Keep filesystem grant effect distinct from scheduler-blocking synchronous file work.
const SYNC_FS_READ: u64 = 1 << 32;
pub fn valid_file_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name.as_bytes()[0].is_ascii_alphanumeric()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}
pub fn valid_cloud_project(s: &str) -> bool {
    !s.starts_with("demo-")
        && (6..=30).contains(&s.len())
        && s.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && !s.ends_with('-')
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
pub fn valid_firestore_auth(s: &str) -> bool {
    matches!(s, "firebase_id" | "iam_oauth")
}
pub fn valid_demo_project(s: &str) -> bool {
    s.starts_with("demo-")
        && (6..=30).contains(&s.len())
        && !s.ends_with('-')
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
pub fn valid_store(n: &str) -> bool {
    !n.is_empty()
        && n.len() <= 64
        && n.as_bytes()[0].is_ascii_alphabetic()
        && n.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}
#[derive(Debug, Default)]
pub struct Report {
    pub entry: u64,
    pub functions: BTreeMap<String, u64>,
    pub required: u64,
    pub http_static_ports: BTreeSet<i64>,
    pub dynamic_listen: bool,
    pub unauthenticated_listener: bool,
    pub hydration: bool,
    pub scoped_users: bool,
    pub redis_names: BTreeSet<String>,
    pub maria_names: BTreeSet<String>,
    pub mongo_names: BTreeSet<String>,
    pub firestore_names: BTreeSet<String>,
    pub firestore_cloud_names: BTreeSet<String>,
    pub firestore_cloud_modes: BTreeSet<String>,
    pub pg_names: BTreeSet<String>,
    pub store_names: BTreeSet<String>,
    pub read_files: BTreeSet<String>,
    http_handlers: BTreeSet<String>,
}
impl Report {
    /// Only deterministic computation and bounded in-memory resources are benchmarkable.
    pub fn windows_backend_supported(&self) -> bool {
        // Initial scoped Windows native backend: the shared HTTP transport,
        // memory and NTFS durable SQLite, Redis, PostgreSQL, MariaDB, MongoDB and Firestore emulator/cloud. Filesystem reads and hydration remain denied.
        let unported = FS_READ;
        self.required & unported == 0 && !self.hydration
    }
    pub fn benchmark_safe(&self) -> bool {
        self.required & !(HEAP | LIST) == 0
    }
    pub fn tls(&self) -> bool {
        self.required & TLS != 0
    }
    pub fn auth(&self) -> bool {
        self.required & AUTH != 0
    }
    pub fn http(&self) -> bool {
        self.required & HTTP != 0
    }
    pub fn listens(&self, name: &str) -> bool {
        self.functions
            .get(name)
            .is_some_and(|bits| bits & HTTP != 0)
    }
    pub fn redis(&self) -> bool {
        self.required & REDIS != 0
    }
    pub fn firestore_cloud(&self) -> bool {
        self.required & FIRESTORE_CLOUD != 0
    }
    pub fn firestore_cloud_delete(&self) -> bool {
        self.required & FIRESTORE_CLOUD_DELETE != 0
    }
    pub fn firestore_cloud_write(&self) -> bool {
        self.required & FIRESTORE_CLOUD_WRITE != 0
    }
    pub fn firestore(&self) -> bool {
        self.required & FIRESTORE != 0
    }
    pub fn firestore_delete(&self) -> bool {
        self.required & FIRESTORE_DELETE != 0
    }
    pub fn firestore_write(&self) -> bool {
        self.required & FIRESTORE_WRITE != 0
    }
    pub fn mongo(&self) -> bool {
        self.required & MONGO != 0
    }
    pub fn mongo_delete(&self) -> bool {
        self.required & MONGO_DELETE != 0
    }
    pub fn mongo_write(&self) -> bool {
        self.required & MONGO_WRITE != 0
    }
    pub fn maria(&self) -> bool {
        self.required & MARIA != 0
    }
    pub fn maria_write(&self) -> bool {
        self.required & MARIA_WRITE != 0
    }
    pub fn pg_write(&self) -> bool {
        self.required & PG_WRITE != 0
    }
    pub fn pg(&self) -> bool {
        self.required & PG != 0
    }
    pub fn db(&self) -> bool {
        self.required & (DB | STORE) != 0
    }
    pub fn store(&self) -> bool {
        self.required & STORE != 0
    }
    pub fn api(&self) -> bool {
        self.required & API != 0
    }
    pub fn ui(&self) -> bool {
        self.required & UI != 0
    }
    pub fn task(&self) -> bool {
        self.required & (TASK | TIMER | CHANNEL) != 0
    }
    pub fn fs_read(&self) -> bool {
        self.required & FS_READ != 0
    }
    pub fn process_args(&self) -> bool {
        self.required & PROCESS_ARGS != 0
    }
    pub fn stdin_read(&self) -> bool {
        self.required & STDIN_READ != 0
    }
    pub fn firestore_unsafe_handler(&self) -> bool {
        self.http_handlers.iter().any(|name| {
            self.functions
                .get(name)
                .is_some_and(|b| b & (FIRESTORE_FAIL_STOP | HTTP) != 0)
        })
    }
    pub fn http_reads_input(&self) -> bool {
        self.http_handlers
            .iter()
            .any(|name| self.functions.get(name).is_some_and(|b| b & INPUT != 0))
    }
    pub fn transaction_forbidden(&self, n: &str) -> bool {
        self.functions.get(n).is_some_and(|b| {
            b & (HTTP
                | UI
                | TASK
                | TIMER
                | CHANNEL
                | API
                | TXN
                | STORE_ADMIN
                | PG
                | REDIS
                | MARIA
                | MONGO
                | FIRESTORE
                | FIRESTORE_CLOUD
                | INPUT)
                != 0
        })
    }
    pub fn blocking_in_task(&self, n: &str) -> bool {
        self.functions.get(n).is_some_and(|b| {
            b & (HTTP
                | DB
                | UI
                | TASK
                | STORE
                | API
                | PG
                | REDIS
                | MARIA
                | MONGO
                | FIRESTORE
                | FIRESTORE_CLOUD
                | PROCESS_ARGS
                | STDIN_READ
                | SYNC_FS_READ)
                != 0
        })
    }
    pub fn json(&self) -> String {
        fn list(bits: u64) -> String {
            format!(
                "[{}]",
                [
                    (HTTP, "network.listen"),
                    (DB, "database.memory"),
                    (UI, "ui.dom"),
                    (TASK, "task.schedule"),
                    (TIMER, "task.timer"),
                    (CHANNEL, "task.channel"),
                    (HEAP, "memory.text"),
                    (STORE, "database.store"),
                    (API, "network.contract"),
                    (TXN, "database.transaction"),
                    (STORE_ADMIN, "database.admin"),
                    (AUTH, "network.auth"),
                    (TLS, "network.tls"),
                    (LIST, "memory.list"),
                    (FS_READ, "filesystem.read"),
                    (PROCESS_ARGS, "process.args"),
                    (STDIN_READ, "io.stdin"),
                    (PG, "database.postgres"),
                    (PG_WRITE, "database.postgres.write"),
                    (REDIS, "database.redis"),
                    (MARIA, "database.mariadb"),
                    (MARIA_WRITE, "database.mariadb.write"),
                    (MONGO, "database.mongodb"),
                    (MONGO_WRITE, "database.mongodb.write"),
                    (MONGO_DELETE, "database.mongodb.delete"),
                    (FIRESTORE, "database.firestore.emulator"),
                    (FIRESTORE_WRITE, "database.firestore.emulator.write"),
                    (FIRESTORE_DELETE, "database.firestore.emulator.delete"),
                    (FIRESTORE_CLOUD, "database.firestore.cloud"),
                    (FIRESTORE_CLOUD_WRITE, "database.firestore.cloud.write"),
                    (FIRESTORE_CLOUD_DELETE, "database.firestore.cloud.delete")
                ]
                .into_iter()
                .filter(|(b, _)| bits & b != 0)
                .map(|(_, s)| q(s))
                .collect::<Vec<_>>()
                .join(",")
            )
        }
        let funcs = self
            .functions
            .iter()
            .map(|(n, b)| format!("{{\"name\":{},\"effects\":{}}}", q(n), list(*b)))
            .collect::<Vec<_>>()
            .join(",");
        let mut result = format!("{{\"entry\":{},\"functions\":[{funcs}],\"required\":{},\"http_static_ports\":[{}],\"dynamic_listen\":{},\"database_stores\":[{}],\"database_postgres\":[{}],\"database_redis\":[{}],\"database_mariadb\":[{}],\"database_mongodb\":[{}],\"database_firestore_emulator\":[{}],\"database_firestore_cloud\":[{}],\"database_firestore_cloud_auth\":[{}],\"read_files\":[{}]}}",list(self.entry),list(self.required),self.http_static_ports.iter().map(ToString::to_string).collect::<Vec<_>>().join(","),self.dynamic_listen,self.store_names.iter().map(|n|q(n)).collect::<Vec<_>>().join(","),self.pg_names.iter().map(|n|q(n)).collect::<Vec<_>>().join(","),self.redis_names.iter().map(|n|q(n)).collect::<Vec<_>>().join(","),self.maria_names.iter().map(|n|q(n)).collect::<Vec<_>>().join(","),self.mongo_names.iter().map(|n|q(n)).collect::<Vec<_>>().join(","),self.firestore_names.iter().map(|n|q(n)).collect::<Vec<_>>().join(","),self.firestore_cloud_names.iter().map(|n|q(n)).collect::<Vec<_>>().join(","),self.firestore_cloud_modes.iter().map(|n|q(n)).collect::<Vec<_>>().join(","),self.read_files.iter().map(|n|q(n)).collect::<Vec<_>>().join(","));
        if self.hydration {
            result.pop();
            result.push_str(",\"network_hydrate\":true}");
        }
        if self.scoped_users {
            result.pop();
            result.push_str(",\"network_users\":true}");
        }
        result
    }
}
#[derive(Default)]
struct Scan {
    bits: u64,
    calls: BTreeSet<String>,
}
impl Scan {
    fn expr(&mut self, e: &Expr, report: &mut Report) {
        match &e.kind {
            ExprKind::Call(n, args) => {
                if let Some((begin, stride)) = crate::async_check::group_shape(n) {
                    self.bits |= TASK;
                    for a in args.iter().skip(begin).step_by(stride) {
                        if let ExprKind::Name(f) = &a.kind {
                            self.calls.insert(f.clone());
                        }
                    }
                } else if n == "std.task.sleep" {
                    self.bits |= TIMER;
                } else if n == "std.task.send" || n == "std.task.recv" {
                    self.bits |= CHANNEL;
                } else if n == "std.task.recv_for" || n == "std.task.send_for" {
                    self.bits |= CHANNEL | TIMER;
                } else if matches!(
                    n.as_str(),
                    "std.http.serve_routes"
                        | "std.http.serve_routes_auth"
                        | "std.http.serve_routes_tls"
                        | "std.http.serve_routes_tls_auth"
                        | "std.http.serve_routes_tls_users"
                ) {
                    self.bits |= HTTP;
                    if n.ends_with("_auth") || n.ends_with("_users") {
                        self.bits |= AUTH;
                        report.scoped_users |= n.ends_with("_users");
                    } else {
                        report.unauthenticated_listener = true;
                    }
                    if n.contains("_tls") {
                        self.bits |= TLS;
                    }
                    for arg in args.iter().skip(4).step_by(3) {
                        if let ExprKind::Name(f) = &arg.kind {
                            self.calls.insert(f.clone());
                            report.http_handlers.insert(f.clone());
                        }
                    }
                    if args
                        .iter()
                        .skip(2)
                        .step_by(3)
                        .any(|a| matches!(&a.kind,ExprKind::Str(s) if s=="GET_HYDRATE"))
                    {
                        report.hydration = true;
                    }
                    if args.iter().skip(2).step_by(3).any(
                        |a| matches!(&a.kind,ExprKind::Str(s) if s=="GET_TEXT" || s=="POST_TEXT" || s=="GET_PAGE" || s=="GET_HYDRATE"),
                    ) {
                        self.bits |= HEAP;
                    }
                    if let Some(Expr {
                        kind: ExprKind::Int(port),
                        ..
                    }) = args.first()
                    {
                        report.http_static_ports.insert(*port);
                    } else {
                        report.dynamic_listen = true;
                    }
                } else if [
                    "std.http.serve",
                    "std.http.serve_route",
                    "std.http.serve_api",
                    "std.http.serve_json",
                    "std.http.serve_json_post",
                    "std.http.serve_json_text",
                    "std.http.serve_json_text_post",
                ]
                .contains(&n.as_str())
                {
                    if [
                        "std.http.serve_route",
                        "std.http.serve_api",
                        "std.http.serve_json",
                        "std.http.serve_json_post",
                        "std.http.serve_json_text",
                        "std.http.serve_json_text_post",
                    ]
                    .contains(&n.as_str())
                    {
                        if let Some(Expr {
                            kind: ExprKind::Name(f),
                            ..
                        }) = args.get(2)
                        {
                            self.calls.insert(f.clone());
                            report.http_handlers.insert(f.clone());
                        }
                    }
                    self.bits |= HTTP;
                    report.unauthenticated_listener = true;
                    if matches!(
                        n.as_str(),
                        "std.http.serve_json_text" | "std.http.serve_json_text_post"
                    ) {
                        self.bits |= HEAP;
                    }
                    if let Some(Expr {
                        kind: ExprKind::Int(p),
                        ..
                    }) = args.first()
                    {
                        report.http_static_ports.insert(*p);
                    } else {
                        report.dynamic_listen = true;
                    }
                } else if n.starts_with("std.collections.") {
                    self.bits |= LIST;
                } else if n == "std.io.arg_count" || n == "std.io.arg" {
                    self.bits |= PROCESS_ARGS;
                    if n == "std.io.arg" {
                        self.bits |= HEAP;
                    }
                } else if n == "std.io.read_stdin" {
                    self.bits |= STDIN_READ | HEAP;
                } else if n == "std.fs.read_text" || n == "std.fs.read_int_for" {
                    self.bits |= HEAP | FS_READ;
                    if n == "std.fs.read_text" {
                        self.bits |= SYNC_FS_READ;
                    } else {
                        self.bits |= TIMER;
                    }
                    if let Some(Expr {
                        kind: ExprKind::Str(name),
                        ..
                    }) = args.first()
                    {
                        report.read_files.insert(name.clone());
                    }
                } else if n.starts_with("std.text.") || n.starts_with("std.json.") {
                    self.bits |= HEAP;
                } else if n.starts_with("std.db.firestore_cloud_") {
                    self.bits |= FIRESTORE_CLOUD;
                    if n != "std.db.firestore_cloud_try_get_int" {
                        self.bits |= FIRESTORE_FAIL_STOP;
                    }
                    if n.starts_with("std.db.firestore_cloud_insert_")
                        || n.starts_with("std.db.firestore_cloud_update_")
                        || n.starts_with("std.db.firestore_cloud_delete_")
                    {
                        self.bits |= FIRESTORE_CLOUD_WRITE;
                    }
                    if n.starts_with("std.db.firestore_cloud_delete_") {
                        self.bits |= FIRESTORE_CLOUD_DELETE;
                    }
                    if n == "std.db.firestore_cloud_open" {
                        if let [Expr {
                            kind: ExprKind::Str(name),
                            ..
                        }, Expr {
                            kind: ExprKind::Str(mode),
                            ..
                        }] = args.as_slice()
                        {
                            report.firestore_cloud_names.insert(name.clone());
                            report.firestore_cloud_modes.insert(mode.clone());
                        }
                    }
                } else if n.starts_with("std.db.firestore_") {
                    self.bits |= FIRESTORE;
                    if n != "std.db.firestore_try_get_int" {
                        self.bits |= FIRESTORE_FAIL_STOP;
                    }
                    if n.starts_with("std.db.firestore_insert_")
                        || n.starts_with("std.db.firestore_update_")
                        || n.starts_with("std.db.firestore_delete_")
                    {
                        self.bits |= FIRESTORE_WRITE;
                    }
                    if n.starts_with("std.db.firestore_delete_") {
                        self.bits |= FIRESTORE_DELETE;
                    }
                    if n == "std.db.firestore_open" {
                        if let Some(Expr {
                            kind: ExprKind::Str(name),
                            ..
                        }) = args.first()
                        {
                            report.firestore_names.insert(name.clone());
                        }
                    }
                } else if n.starts_with("std.db.mongo_") {
                    self.bits |= MONGO;
                    if n.starts_with("std.db.mongo_insert_")
                        || n.starts_with("std.db.mongo_update_")
                        || n.starts_with("std.db.mongo_delete_")
                    {
                        self.bits |= MONGO_WRITE;
                    }
                    if n.starts_with("std.db.mongo_delete_") {
                        self.bits |= MONGO_DELETE;
                    }
                    if n == "std.db.mongo_open" {
                        if let Some(Expr {
                            kind: ExprKind::Str(name),
                            ..
                        }) = args.first()
                        {
                            report.mongo_names.insert(name.clone());
                        }
                    }
                } else if n.starts_with("std.db.maria_") {
                    self.bits |= MARIA;
                    if matches!(n.as_str(), "std.db.maria_exec" | "std.db.maria_bind_int") {
                        self.bits |= MARIA_WRITE;
                    }
                    if n == "std.db.maria_open" {
                        if let Some(Expr {
                            kind: ExprKind::Str(name),
                            ..
                        }) = args.first()
                        {
                            report.maria_names.insert(name.clone());
                        }
                    }
                } else if n.starts_with("std.db.redis_") {
                    self.bits |= REDIS;
                    if n == "std.db.redis_open" {
                        if let Some(Expr {
                            kind: ExprKind::Str(name),
                            ..
                        }) = args.first()
                        {
                            report.redis_names.insert(name.clone());
                        }
                    }
                } else if n.starts_with("std.db.pg_") {
                    self.bits |= PG;
                    if matches!(
                        n.as_str(),
                        "std.db.pg_exec"
                            | "std.db.pg_bind_int"
                            | "std.db.pg_bind_text_owned"
                            | "std.db.pg_bind_int_text"
                    ) {
                        self.bits |= PG_WRITE;
                    }
                    if matches!(
                        n.as_str(),
                        "std.db.pg_bind_text_owned"
                            | "std.db.pg_bind_int_text"
                            | "std.db.pg_query_text"
                            | "std.db.pg_query_text_int"
                            | "std.db.pg_query_text_owned"
                    ) {
                        self.bits |= HEAP;
                    }
                    if n == "std.db.pg_open" {
                        if let Some(Expr {
                            kind: ExprKind::Str(name),
                            ..
                        }) = args.first()
                        {
                            report.pg_names.insert(name.clone());
                        }
                    }
                } else if n.starts_with("std.db.") {
                    self.bits |= DB;
                    if n == "std.db.transaction" {
                        self.bits |= STORE | TXN;
                        if let Some(Expr {
                            kind: ExprKind::Name(f),
                            ..
                        }) = args.last()
                        {
                            self.calls.insert(f.clone());
                        }
                    }
                    if matches!(n.as_str(), "std.db.open_store" | "std.db.migrate") {
                        self.bits |= STORE_ADMIN;
                    }
                    if [
                        "std.db.bind_text_owned",
                        "std.db.bind_int_text",
                        "std.db.query_text",
                        "std.db.query_text_int",
                        "std.db.query_text_owned",
                    ]
                    .contains(&n.as_str())
                    {
                        self.bits |= HEAP;
                    }
                    if ["std.db.open_store", "std.db.migrate", "std.db.version"]
                        .contains(&n.as_str())
                    {
                        self.bits |= STORE;
                        if n == "std.db.open_store" {
                            if let Some(Expr {
                                kind: ExprKind::Str(name),
                                ..
                            }) = args.first()
                            {
                                report.store_names.insert(name.clone());
                            }
                        }
                    }
                } else if n.starts_with("std.api.") {
                    self.bits |= API;
                    if matches!(n.as_str(), "std.api.get_text" | "std.api.post_text") {
                        self.bits |= HEAP;
                    }
                    if n != "std.api.cancel" {
                        if let Some(Expr {
                            kind: ExprKind::Name(f),
                            ..
                        }) = args.last()
                        {
                            self.calls.insert(f.clone());
                        }
                    }
                } else if n.starts_with("std.ui.") {
                    self.bits |= UI;
                    if matches!(n.as_str(), "std.ui.read_text" | "std.ui.set_text_owned") {
                        self.bits |= HEAP;
                    }
                    if matches!(n.as_str(), "std.ui.on_click" | "std.ui.on_click_int") {
                        if let Some(Expr {
                            kind: ExprKind::Name(f),
                            ..
                        }) = args.get(if n == "std.ui.on_click_int" { 2 } else { 1 })
                        {
                            self.calls.insert(f.clone());
                        }
                    }
                } else {
                    self.calls.insert(n.clone());
                }
                for a in args {
                    self.expr(a, report);
                }
            }
            ExprKind::Unary(_, a) | ExprKind::Field(a, _) => self.expr(a, report),
            ExprKind::Binary(_, a, b) | ExprKind::Index(a, b) => {
                self.expr(a, report);
                self.expr(b, report);
            }
            ExprKind::Array(v) => {
                for a in v {
                    self.expr(a, report);
                }
            }
            ExprKind::Record(_, v) => {
                for (_, a) in v {
                    self.expr(a, report);
                }
            }
            _ => {}
        }
    }
    fn stmts(&mut self, b: &[Stmt], r: &mut Report) {
        for st in b {
            match &st.kind {
                StmtKind::Let(_, _, _, annotation, e) => {
                    if let Some(t) = annotation.filter(|t| t.heap_variant()) {
                        if t.requires_text() {
                            self.bits |= HEAP;
                        }
                        if t.requires_list() {
                            self.bits |= LIST;
                        }
                    }
                    self.expr(e, r);
                }
                StmtKind::Unpack(_, e)
                | StmtKind::Assign(_, _, e)
                | StmtKind::SetField(_, _, e)
                | StmtKind::Expr(e) => self.expr(e, r),
                StmtKind::SetPlace(_, steps, e) => {
                    for step in steps {
                        if let PlaceStep::Index(i) = step {
                            self.expr(i, r)
                        }
                    }
                    self.expr(e, r);
                }
                StmtKind::SetIndex(_, i, e) => {
                    self.expr(i, r);
                    self.expr(e, r);
                }
                StmtKind::Await(e) | StmtKind::AwaitRecv(_, _, _, e) => self.expr(e, r),
                StmtKind::Return(e) => {
                    if let Some(e) = e {
                        self.expr(e, r);
                    }
                }
                StmtKind::If(e, a, b) => {
                    self.expr(e, r);
                    self.stmts(a, r);
                    self.stmts(b, r);
                }
                StmtKind::While(e, b) | StmtKind::ForEach(_, e, b) => {
                    self.expr(e, r);
                    self.stmts(b, r);
                }
                StmtKind::For(_, a, b, c) => {
                    self.expr(a, r);
                    self.expr(b, r);
                    self.stmts(c, r);
                }
                StmtKind::Borrow(_, _, _, body) => self.stmts(body, r),
                StmtKind::Match(e, arms) => {
                    self.expr(e, r);
                    for a in arms {
                        self.stmts(&a.body, r);
                    }
                }
            }
        }
    }
}
pub fn analyze(p: &Program) -> Report {
    let mut report = Report::default();
    let mut scans = BTreeMap::new();
    for f in &p.functions {
        let mut scan = Scan::default();
        if f.asynchronous {
            scan.bits |= TIMER;
        }
        for t in f.params.iter().filter_map(|(_, t)| *t).chain(f.ret) {
            if t.heap_owner() && t.requires_text() {
                scan.bits |= HEAP;
            }
            if t.heap_owner() && t.requires_list() {
                scan.bits |= LIST;
            }
        }
        scan.stmts(&f.body, &mut report);
        scans.insert(f.name.clone(), scan);
    }
    let mut entry = Scan::default();
    entry.stmts(&p.entry, &mut report);
    if scans.contains_key("main") {
        entry.calls.insert("main".into());
    }
    // An empty function name cannot be produced by the parser.
    scans.insert(String::new(), entry);
    let mut callers: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut bits: BTreeMap<String, u64> = scans.iter().map(|(n, s)| (n.clone(), s.bits)).collect();
    let mut queue: VecDeque<String> = bits
        .iter()
        .filter(|(_, b)| **b != 0)
        .map(|(n, _)| n.clone())
        .collect();
    for (n, scan) in &scans {
        for target in &scan.calls {
            if scans.contains_key(target) {
                callers.entry(target.clone()).or_default().push(n.clone());
            }
        }
    }
    while let Some(n) = queue.pop_front() {
        let b = bits[&n];
        if let Some(cs) = callers.get(&n) {
            for c in cs {
                let old = bits[c];
                let new = old | b;
                if new != old {
                    bits.insert(c.clone(), new);
                    queue.push_back(c.clone());
                }
            }
        }
    }
    report.required = bits.values().fold(0, |a, b| a | b);
    report.entry = bits.remove("").unwrap_or(0);
    report.functions = bits;
    report
}
