//! Combined native link unit: one copy of Rust runtime for HTTP and database.
#[path = "../../db/src/lib.rs"]
pub mod db;
#[cfg(windows)]
#[path = "../../firestore/src/lib.rs"]
pub mod firestore;
#[path = "../../http/src/lib.rs"]
pub mod http;
#[cfg(windows)]
#[path = "../../mariadb/src/lib.rs"]
pub mod mariadb;
#[cfg(windows)]
#[path = "../../mongodb/src/lib.rs"]
pub mod mongodb;
#[cfg(windows)]
#[path = "../../redis/src/lib.rs"]
pub mod redis;
#[path = "../../task/src/lib.rs"]
pub mod task;
#[path = "../../text/src/lib.rs"]
pub mod text;

// Bridges use safe Rust-owned temporary strings, never a pointer stored by
// SQLite or the Text registry. The two runtime mutexes are never held together.
use std::ffi::c_char;
/// # Safety
/// SQL must be the compiler-provided static UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn tern_db_bind_text_owned(sql: *const c_char, handle: i64) -> i64 {
    let value = text::copy_bounded(handle, db::MAX_TEXT_VALUE);
    db::bind_owned_text(unsafe { db::static_text(sql) }, &value)
}
/// # Safety
/// SQL must be the compiler-provided static UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn tern_db_bind_int_text(sql: *const c_char, id: i64, handle: i64) -> i64 {
    let value = text::copy_bounded(handle, db::MAX_TEXT_VALUE);
    db::bind_int_owned_text(unsafe { db::static_text(sql) }, id, &value)
}
/// # Safety
/// SQL must be the compiler-provided static UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn tern_db_query_text(sql: *const c_char) -> i64 {
    let result = db::query_owned_text(unsafe { db::static_text(sql) });
    text::import_owned(result)
}
/// # Safety
/// SQL must be the compiler-provided static UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn tern_db_query_text_int(sql: *const c_char, id: i64) -> i64 {
    let result = db::query_owned_text_int(unsafe { db::static_text(sql) }, id);
    text::import_owned(result)
}
/// # Safety
/// SQL must be the compiler-provided static UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn tern_db_query_text_owned(sql: *const c_char, handle: i64) -> i64 {
    let value = text::copy_bounded(handle, db::MAX_TEXT_VALUE);
    let result = db::query_owned_text_by_text(unsafe { db::static_text(sql) }, &value);
    text::import_owned(result)
}

// Prepared PostgreSQL parameters copy named affine Text before network I/O;
// result data is bounded UTF-8 and imported into the existing arena only after
// the complete single-row protocol succeeds. No pointer crosses runtime locks.
/// # Safety
/// SQL is compiler-provided static NUL-terminated UTF-8.
#[no_mangle]
pub unsafe extern "C" fn tern_db_pg_bind_text_owned(sql: *const c_char, handle: i64) -> i64 {
    let value = text::copy_bounded(handle, db::MAX_TEXT_VALUE);
    db::pg_bind_owned_text(unsafe { std::ffi::CStr::from_ptr(sql) }, &value)
}
/// # Safety
/// SQL is compiler-provided static NUL-terminated UTF-8.
#[no_mangle]
pub unsafe extern "C" fn tern_db_pg_bind_int_text(sql: *const c_char, id: i64, handle: i64) -> i64 {
    let value = text::copy_bounded(handle, db::MAX_TEXT_VALUE);
    db::pg_bind_int_owned_text(unsafe { std::ffi::CStr::from_ptr(sql) }, id, &value)
}
/// # Safety
/// SQL is compiler-provided static NUL-terminated UTF-8.
#[no_mangle]
pub unsafe extern "C" fn tern_db_pg_query_text(sql: *const c_char) -> i64 {
    text::import_owned(db::pg_query_owned_text(unsafe {
        std::ffi::CStr::from_ptr(sql)
    }))
}
/// # Safety
/// SQL is compiler-provided static NUL-terminated UTF-8.
#[no_mangle]
pub unsafe extern "C" fn tern_db_pg_query_text_int(sql: *const c_char, id: i64) -> i64 {
    text::import_owned(db::pg_query_owned_text_int(
        unsafe { std::ffi::CStr::from_ptr(sql) },
        id,
    ))
}
/// # Safety
/// SQL is compiler-provided static NUL-terminated UTF-8.
#[no_mangle]
pub unsafe extern "C" fn tern_db_pg_query_text_owned(sql: *const c_char, handle: i64) -> i64 {
    let value = text::copy_bounded(handle, db::MAX_TEXT_VALUE);
    text::import_owned(db::pg_query_owned_text_by_text(
        unsafe { std::ffi::CStr::from_ptr(sql) },
        &value,
    ))
}
