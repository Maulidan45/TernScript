//! Bounded SQLite in memory, with optional explicit private-directory snapshots.
//! SQL never receives a filesystem path, connection pointer, attached file or extension.
mod pg;
#[cfg(unix)]
mod store;
#[cfg(windows)]
#[path = "store_windows.rs"]
mod store;
use rusqlite::{
    config::DbConfig,
    ffi,
    hooks::{AuthAction, AuthContext, Authorization},
    limits::Limit,
    types::ValueRef,
    Connection, OptionalExtension, Params, MAIN_DB,
};
use sha2::{Digest, Sha256};
use std::{
    ffi::{c_char, CStr},
    sync::{
        atomic::{AtomicU8, Ordering},
        Arc, Mutex, OnceLock,
    },
    time::{Duration, Instant},
};
use store::Store;
pub const MAX_TEXT_VALUE: usize = 65536;
const NORMAL: u8 = 0;
const MIGRATION: u8 = 1;
const INTERNAL: u8 = 2;
const TXN_MAX_OPERATIONS: usize = 256;
const TXN_DEADLINE: Duration = Duration::from_secs(5);
struct AppTransaction {
    owner: std::thread::ThreadId,
    started: Instant,
    operations: usize,
}
struct Db {
    con: Connection,
    mode: Arc<AtomicU8>,
    store: Option<Store>,
    app_transaction: Option<AppTransaction>,
}
static DB: OnceLock<Mutex<Db>> = OnceLock::new();
fn stop(message: &str) -> ! {
    eprintln!("TERN-R0301: {message}");
    std::process::exit(72)
}
fn invalid() -> rusqlite::Error {
    rusqlite::Error::InvalidQuery
}
fn reserved(n: &str) -> bool {
    n.to_ascii_lowercase().starts_with("__tern_")
}
fn authorize(ctx: AuthContext<'_>, mode: u8, persistent: bool) -> Authorization {
    use AuthAction::*;
    if mode == INTERNAL {
        return Authorization::Allow;
    }
    if ctx
        .database_name
        .is_some_and(|n| n != "main" && n != "temp")
    {
        return Authorization::Deny;
    }
    if ctx.accessor.is_some() {
        return Authorization::Deny;
    }
    let ddl = !persistent || mode == MIGRATION;
    match ctx.action {
        CreateTable { table_name } | DropTable { table_name } if ddl && !reserved(table_name) => {
            Authorization::Allow
        }
        CreateIndex {
            index_name,
            table_name,
        }
        | DropIndex {
            index_name,
            table_name,
        } if ddl && !reserved(table_name) && !reserved(index_name) => Authorization::Allow,
        Insert { table_name }
        | Delete { table_name }
        | Update { table_name, .. }
        | Read { table_name, .. }
            if !reserved(table_name) =>
        {
            Authorization::Allow
        }
        Reindex { index_name } if ddl && !reserved(index_name) => Authorization::Allow,
        Select | Recursive => Authorization::Allow,
        Transaction { .. } | Savepoint { .. } if !persistent => Authorization::Allow,
        Function { function_name }
            if [
                "count", "sum", "min", "max", "avg", "abs", "length", "coalesce", "ifnull",
                "lower", "upper", "typeof", "like", "glob",
            ]
            .contains(&function_name) =>
        {
            Authorization::Allow
        }
        _ => Authorization::Deny,
    }
}
fn budget<T>(
    con: &mut Connection,
    f: impl FnOnce(&Connection) -> rusqlite::Result<T>,
) -> rusqlite::Result<T> {
    let start = Instant::now();
    let mut calls = 0;
    con.progress_handler(
        1000,
        Some(move || {
            calls += 1;
            calls >= 1000 || start.elapsed() > Duration::from_secs(2)
        }),
    )?;
    let out = f(con);
    con.progress_handler(0, None::<fn() -> bool>)?;
    out
}
struct Restore<'a>(&'a AtomicU8, u8);
impl Drop for Restore<'_> {
    fn drop(&mut self) {
        self.0.store(self.1, Ordering::Relaxed);
    }
}
fn with_mode<T>(mode: &AtomicU8, next: u8, f: impl FnOnce() -> T) -> T {
    let old = mode.swap(next, Ordering::Relaxed);
    let _guard = Restore(mode, old);
    f()
}
fn configure(con: &Connection) -> rusqlite::Result<()> {
    con.pragma_update(None, "temp_store", "MEMORY")?;
    con.pragma_update(None, "trusted_schema", "OFF")?;
    con.pragma_update(None, "foreign_keys", "ON")?;
    for (config, expected) in [
        (DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true),
        (DbConfig::SQLITE_DBCONFIG_ENABLE_TRIGGER, false),
        (DbConfig::SQLITE_DBCONFIG_ENABLE_VIEW, false),
        (DbConfig::SQLITE_DBCONFIG_DQS_DML, false),
        (DbConfig::SQLITE_DBCONFIG_DQS_DDL, false),
    ] {
        if con.set_db_config(config, expected)? != expected {
            return Err(invalid());
        }
    }
    con.pragma_update(None, "page_size", 4096)?;
    let cap: i64 = con.query_row("PRAGMA max_page_count=1024", [], |r| r.get(0))?;
    if cap > 1024 {
        return Err(invalid());
    }
    for (limit, cap) in [
        (Limit::SQLITE_LIMIT_LENGTH, 1_000_000),
        (Limit::SQLITE_LIMIT_SQL_LENGTH, 8192),
        (Limit::SQLITE_LIMIT_COLUMN, 64),
        (Limit::SQLITE_LIMIT_ATTACHED, 0),
        (Limit::SQLITE_LIMIT_EXPR_DEPTH, 64),
        (Limit::SQLITE_LIMIT_VARIABLE_NUMBER, 16),
    ] {
        con.set_limit(limit, cap)?;
        if con.limit(limit)? > cap {
            return Err(invalid());
        }
    }
    Ok(())
}
fn deserialize(con: &Connection, body: &[u8]) -> rusqlite::Result<()> {
    // SAFETY: store checked header/length/hash. SQLite owns a fixed-size buffer
    // allocated by sqlite3_malloc64; FREEONCLOSE also frees on failure.
    // RESIZEABLE is deliberately absent, hard maximum 4 MiB.
    unsafe {
        let ptr = ffi::sqlite3_malloc64(store::MAX_DB as u64).cast::<u8>();
        if ptr.is_null() {
            return Err(invalid());
        }
        std::ptr::write_bytes(ptr, 0, store::MAX_DB);
        std::ptr::copy_nonoverlapping(body.as_ptr(), ptr, body.len());
        let rc = ffi::sqlite3_deserialize(
            con.handle(),
            c"main".as_ptr(),
            ptr,
            body.len() as i64,
            store::MAX_DB as i64,
            ffi::SQLITE_DESERIALIZE_FREEONCLOSE,
        );
        if rc != ffi::SQLITE_OK {
            return Err(invalid());
        }
    }
    Ok(())
}
impl Db {
    fn memory() -> Self {
        if std::env::var("TERN_ALLOW_DB").as_deref() != Ok("memory") {
            stop("memory database permission denied")
        }
        Self::new(None, None).unwrap_or_else(|_| stop("cannot initialize memory database"))
    }
    fn new(store: Option<Store>, body: Option<Vec<u8>>) -> rusqlite::Result<Self> {
        let mut con = Connection::open_in_memory()?;
        if let Some(bytes) = body.as_ref() {
            deserialize(&con, bytes)?;
        }
        configure(&con)?;
        let persistent = store.is_some();
        if persistent {
            budget(&mut con, |con| {
                if body.is_some() {
                    let check: String = con.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
                    if check != "ok" {
                        return Err(invalid());
                    }
                    // Never interpret external triggers/views, and only accept the reserved metadata schema.
                    let mut st = con
                        .prepare("SELECT version,sha256 FROM __tern_migrations ORDER BY version")?;
                    let mut rows = st.query([])?;
                    let mut n = 1i64;
                    while let Some(row) = rows.next()? {
                        let v: i64 = row.get(0)?;
                        let hash: String = row.get(1)?;
                        if v != n
                            || v > 10000
                            || hash.len() != 64
                            || !hash
                                .bytes()
                                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
                        {
                            return Err(invalid());
                        }
                        n += 1;
                    }
                } else {
                    con.execute_batch("CREATE TABLE __tern_migrations(version INTEGER PRIMARY KEY, sha256 TEXT NOT NULL)")?;
                }
                Ok(())
            })?;
        }
        let mode = Arc::new(AtomicU8::new(NORMAL));
        let auth = mode.clone();
        con.authorizer(Some(move |ctx: AuthContext<'_>| {
            authorize(ctx, auth.load(Ordering::Relaxed), persistent)
        }))?;
        Ok(Self {
            con,
            mode,
            store,
            app_transaction: None,
        })
    }
    fn verify_transaction(&self) {
        if let Some(tx) = &self.app_transaction {
            if tx.owner != std::thread::current().id() || self.con.is_autocommit() {
                stop("invalid transaction owner or state");
            }
            if tx.started.elapsed() > TXN_DEADLINE {
                stop("transaction time budget exceeded; no success reported");
            }
        }
    }
    fn transaction_operation(&mut self) {
        self.verify_transaction();
        if let Some(tx) = &mut self.app_transaction {
            if tx.operations >= TXN_MAX_OPERATIONS {
                stop("transaction operation budget exceeded");
            }
            tx.operations += 1;
        }
    }
    fn begin_application_transaction(&mut self) {
        if self.store.is_none() || self.app_transaction.is_some() || !self.con.is_autocommit() {
            stop("transaction requires an idle initialized persistent store");
        }
        with_mode(&self.mode, INTERNAL, || {
            self.con.execute_batch("BEGIN IMMEDIATE")
        })
        .unwrap_or_else(|_| stop("cannot begin transaction"));
        if self.con.is_autocommit() {
            stop("transaction begin state invalid");
        }
        self.app_transaction = Some(AppTransaction {
            owner: std::thread::current().id(),
            started: Instant::now(),
            operations: 0,
        });
    }
    fn finish_application_transaction(&mut self, status: i64) {
        if self.app_transaction.is_none() {
            stop("no active transaction");
        }
        self.verify_transaction();
        let statement = if status == 0 { "COMMIT" } else { "ROLLBACK" };
        with_mode(&self.mode, INTERNAL, || self.con.execute_batch(statement))
            .unwrap_or_else(|_| stop("transaction finish failed; no success reported"));
        if !self.con.is_autocommit() {
            stop("transaction finish state invalid");
        }
        self.app_transaction = None;
        if status == 0 {
            self.persist();
        }
    }
    fn persist(&mut self) {
        if let Some(store) = self.store.as_mut() {
            if !self.con.is_autocommit() {
                stop("cannot snapshot an active transaction")
            }
            let body = with_mode(&self.mode, INTERNAL, || self.con.serialize(MAIN_DB))
                .unwrap_or_else(|_| stop("snapshot serialization failed"));
            if store.save(&body).is_err() {
                stop("snapshot commit failed; no success reported")
            }
        }
    }
    fn version(&self) -> rusqlite::Result<i64> {
        if self.store.is_none() {
            return Err(invalid());
        }
        with_mode(&self.mode, INTERNAL, || {
            self.con.query_row(
                "SELECT coalesce(max(version),0) FROM __tern_migrations",
                [],
                |r| r.get(0),
            )
        })
    }
    fn migrate(&mut self, version: i64, sql: &str) -> rusqlite::Result<i64> {
        if self.app_transaction.is_some()
            || self.store.is_none()
            || !(1..=10000).contains(&version)
            || sql.is_empty()
        {
            return Err(invalid());
        }
        let hash = format!("{:x}", Sha256::digest(sql.as_bytes()));
        let current = self.version()?;
        if version <= current {
            let old: Option<String> = with_mode(&self.mode, INTERNAL, || {
                self.con
                    .query_row(
                        "SELECT sha256 FROM __tern_migrations WHERE version=?1",
                        [version],
                        |r| r.get(0),
                    )
                    .optional()
            })?;
            return if old.as_deref() == Some(hash.as_str()) {
                Ok(0)
            } else {
                Err(invalid())
            };
        }
        if version != current + 1 {
            return Err(invalid());
        }
        with_mode(&self.mode, INTERNAL, || {
            self.con.execute_batch("BEGIN IMMEDIATE")
        })?;
        let result = with_mode(&self.mode, MIGRATION, || self.con.execute_batch(sql))
            .and_then(|_| {
                with_mode(&self.mode, INTERNAL, || {
                    self.con
                        .execute(
                            "INSERT INTO __tern_migrations(version,sha256) VALUES (?1,?2)",
                            rusqlite::params![version, hash],
                        )
                        .map(|_| ())
                })
            })
            .and_then(|_| with_mode(&self.mode, INTERNAL, || self.con.execute_batch("COMMIT")));
        if let Err(e) = result {
            with_mode(&self.mode, INTERNAL, || {
                let _ = self.con.execute_batch("ROLLBACK");
            });
            return Err(e);
        }
        self.persist();
        Ok(1)
    }
}
fn with_db<T>(f: impl FnOnce(&mut Db) -> rusqlite::Result<T>) -> T {
    let mut db = DB
        .get_or_init(|| Mutex::new(Db::memory()))
        .lock()
        .unwrap_or_else(|_| stop("database lock failed"));
    db.transaction_operation();
    let result = f(&mut db).unwrap_or_else(|_| stop("statement or migration failed or was denied"));
    db.verify_transaction();
    result
}
/// # Safety
/// Pointer must be a valid compiler-provided static NUL-terminated UTF-8 string.
pub unsafe fn static_text<'a>(p: *const c_char) -> &'a str {
    if p.is_null() {
        stop("invalid string")
    }
    let s = unsafe { CStr::from_ptr(p) }
        .to_str()
        .unwrap_or_else(|_| stop("invalid UTF-8"));
    if s.len() > 8192 {
        stop("SQL or text parameter too long")
    }
    s
}
fn exec(sql: &str, args: impl Params) -> i64 {
    with_db(|db| {
        let n = budget(&mut db.con, |con| con.execute(sql, args))?;
        if db.app_transaction.is_none() {
            db.persist();
        }
        Ok(n as i64)
    })
}
fn query(sql: &str, args: impl Params) -> i64 {
    if sql.contains(';') {
        stop("scalar query must be a single statement without semicolon")
    }
    with_db(|db| {
        budget(&mut db.con, |con| {
            let mut st = con.prepare(sql)?;
            if !st.readonly() || st.column_count() != 1 {
                return Err(invalid());
            }
            let mut rows = st.query(args)?;
            let n: i64 = rows
                .next()?
                .ok_or(rusqlite::Error::QueryReturnedNoRows)?
                .get(0)?;
            if rows.next()?.is_some() {
                return Err(invalid());
            }
            Ok(n)
        })
    })
}
fn text_parameter(value: &str) -> &str {
    if value.len() > MAX_TEXT_VALUE || value.contains('\0') {
        stop("database Text payload invalid or too large");
    }
    value
}
/// Combined-runtime entry points receive independent, bounded owned Text copies.
pub fn bind_owned_text(sql: &str, value: &str) -> i64 {
    exec(sql, [text_parameter(value)])
}
pub fn bind_int_owned_text(sql: &str, id: i64, value: &str) -> i64 {
    exec(sql, rusqlite::params![id, text_parameter(value)])
}
/// One read-only statement, exactly one column and one row, strict TEXT storage
/// class, valid UTF-8 and bounded bytes. NULL, BLOB, numeric and missing rows
/// are errors; no implicit conversion or default value. Copy while the row is
/// valid and finish the query before any Text registry lock is acquired.
fn query_owned(sql: &str, args: impl Params) -> String {
    if sql.contains(';') {
        stop("scalar query must be a single statement without semicolon");
    }
    with_db(|db| {
        budget(&mut db.con, |con| {
            let mut st = con.prepare(sql)?;
            if !st.readonly() || st.column_count() != 1 {
                return Err(invalid());
            }
            let mut rows = st.query(args)?;
            let row = rows.next()?.ok_or(rusqlite::Error::QueryReturnedNoRows)?;
            let ValueRef::Text(bytes) = row.get_ref(0)? else {
                return Err(invalid());
            };
            if bytes.len() > MAX_TEXT_VALUE || bytes.contains(&0) {
                return Err(invalid());
            }
            let value = std::str::from_utf8(bytes)
                .map_err(|_| invalid())?
                .to_owned();
            if rows.next()?.is_some() {
                return Err(invalid());
            }
            Ok(value)
        })
    })
}
pub fn query_owned_text(sql: &str) -> String {
    query_owned(sql, [])
}
pub fn query_owned_text_int(sql: &str, id: i64) -> String {
    query_owned(sql, [id])
}
pub fn query_owned_text_by_text(sql: &str, value: &str) -> String {
    query_owned(sql, [text_parameter(value)])
}
/// # Safety
/// SQL is a compiler-provided static NUL-terminated UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn tern_db_exec(sql: *const c_char) -> i64 {
    exec(unsafe { static_text(sql) }, [])
}
/// # Safety
/// SQL is a compiler-provided static NUL-terminated UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn tern_db_bind_int(sql: *const c_char, v: i64) -> i64 {
    exec(unsafe { static_text(sql) }, [v])
}
/// # Safety
/// SQL and v are compiler-provided static NUL-terminated UTF-8 strings.
#[no_mangle]
pub unsafe extern "C" fn tern_db_bind_text(sql: *const c_char, v: *const c_char) -> i64 {
    exec(unsafe { static_text(sql) }, [unsafe { static_text(v) }])
}
/// # Safety
/// SQL is a compiler-provided static NUL-terminated UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn tern_db_bind2_int(sql: *const c_char, a: i64, b: i64) -> i64 {
    exec(unsafe { static_text(sql) }, [a, b])
}
/// # Safety
/// SQL is a compiler-provided static NUL-terminated UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn tern_db_query(sql: *const c_char) -> i64 {
    query(unsafe { static_text(sql) }, [])
}
/// # Safety
/// SQL is a compiler-provided static NUL-terminated UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn tern_db_query_int(sql: *const c_char, v: i64) -> i64 {
    query(unsafe { static_text(sql) }, [v])
}
/// # Safety
/// SQL is a compiler-provided static NUL-terminated UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn tern_db_query2_int(sql: *const c_char, a: i64, b: i64) -> i64 {
    query(unsafe { static_text(sql) }, [a, b])
}
/// # Safety
/// name is a compiler-checked static store identifier; grant is separately checked.
#[no_mangle]
pub unsafe extern "C" fn tern_db_open_store(name: *const c_char) -> i64 {
    let name = unsafe { static_text(name) };
    if let Some(db) = DB.get() {
        let db = db.lock().unwrap_or_else(|_| stop("database lock failed"));
        if db.app_transaction.is_some() {
            stop("open_store inside transaction denied");
        }
        if db.store.as_ref().is_some_and(|s| s.name == name) {
            return 0;
        }
        stop("cannot switch database store after initialization")
    }
    let (store, body) = Store::open(name)
        .unwrap_or_else(|_| stop("store permission, path, lock or integrity denied"));
    let db = Db::new(Some(store), body)
        .unwrap_or_else(|_| stop("store schema or database integrity rejected"));
    if DB.set(Mutex::new(db)).is_err() {
        stop("database already initialized")
    }
    0
}
/// # Safety
/// SQL is a compiler-provided literal NUL-terminated UTF-8 migration.
#[no_mangle]
pub unsafe extern "C" fn tern_db_migrate(version: i64, sql: *const c_char) -> i64 {
    let sql = unsafe { static_text(sql) };
    if DB.get().is_none() {
        stop("open_store must precede migrations")
    }
    with_db(|db| {
        // Bound the whole migration, including all statements, under one progress budget.
        let start = Instant::now();
        let mut calls = 0;
        db.con.progress_handler(
            1000,
            Some(move || {
                calls += 1;
                calls >= 1000 || start.elapsed() > Duration::from_secs(2)
            }),
        )?;
        let result = db.migrate(version, sql);
        db.con.progress_handler(0, None::<fn() -> bool>)?;
        result
    })
}
#[no_mangle]
pub extern "C" fn tern_db_version() -> i64 {
    if DB.get().is_none() {
        stop("open_store must precede version")
    }
    with_db(|db| db.version())
}

type TransactionHandler = extern "C" fn(i64, i64) -> i64;
/// Compiler adapter supplies a static synchronous callback, with up to two
/// copied integer arguments (unused slots are zero). No locks are held across
/// the callback. No user SQL transaction controls are granted.
#[no_mangle]
pub extern "C" fn tern_db_transaction(handler: TransactionHandler, a: i64, b: i64) -> i64 {
    let lock = DB
        .get()
        .unwrap_or_else(|| stop("open_store must precede transaction"));
    {
        let mut db = lock.lock().unwrap_or_else(|_| stop("database lock failed"));
        db.begin_application_transaction();
    }
    let status = handler(a, b);
    {
        let mut db = lock.lock().unwrap_or_else(|_| stop("database lock failed"));
        db.finish_application_transaction(status);
    }
    status
}
// Fused runtime bridges: typed prepared parameters and bounded owned results.
// These Rust interfaces carry no raw pointers and do not expose a connection.
pub fn pg_bind_owned_text(sql: &std::ffi::CStr, value: &str) -> i64 {
    pg::bind_text(sql, value)
}
pub fn pg_bind_int_owned_text(sql: &std::ffi::CStr, id: i64, value: &str) -> i64 {
    pg::bind_int_text(sql, id, value)
}
pub fn pg_query_owned_text(sql: &std::ffi::CStr) -> String {
    pg::query_text(sql)
}
pub fn pg_query_owned_text_int(sql: &std::ffi::CStr, id: i64) -> String {
    pg::query_text_int(sql, id)
}
pub fn pg_query_owned_text_by_text(sql: &std::ffi::CStr, value: &str) -> String {
    pg::query_text_owned(sql, value)
}

#[cfg(test)]
mod authorization_tests {
    use super::*;
    #[test]
    fn user_sql_cannot_touch_migration_table_or_transaction() {
        let ctx = |action| AuthContext {
            action,
            database_name: Some("main"),
            accessor: None,
        };
        for mode in [NORMAL, MIGRATION] {
            assert_eq!(
                authorize(
                    ctx(AuthAction::Delete {
                        table_name: "__TERN_MIGRATIONS"
                    }),
                    mode,
                    true
                ),
                Authorization::Deny
            );
            assert_eq!(
                authorize(
                    ctx(AuthAction::Read {
                        table_name: "__tern_migrations",
                        column_name: "version"
                    }),
                    mode,
                    true
                ),
                Authorization::Deny
            );
            assert_eq!(
                authorize(
                    ctx(AuthAction::CreateIndex {
                        index_name: "idx",
                        table_name: "__tern_migrations"
                    }),
                    mode,
                    true
                ),
                Authorization::Deny
            );
            assert_eq!(
                authorize(
                    ctx(AuthAction::CreateTable {
                        table_name: "__tern_hidden"
                    }),
                    mode,
                    true
                ),
                Authorization::Deny
            );
        }
        assert_eq!(
            authorize(
                ctx(AuthAction::CreateTable {
                    table_name: "items"
                }),
                NORMAL,
                true
            ),
            Authorization::Deny
        );
        assert_eq!(
            authorize(
                ctx(AuthAction::CreateTable {
                    table_name: "items"
                }),
                MIGRATION,
                true
            ),
            Authorization::Allow
        );
    }
}
