//! Bounded affine scalar vectors (Int/Float/Bool). Negative IDs cannot alias positive Text IDs.
//! Capacity quota includes reserved but unused vector elements.
use std::{
    collections::BTreeMap,
    sync::{Mutex, MutexGuard, OnceLock},
};
const MAX_LIST: usize = 131_072;
const MAX_CAPACITY: usize = 8_388_608;
const MAX_LIVE: usize = 1024;
struct Entry {
    kind: i64,
    vector: Vec<i64>,
}
#[derive(Default)]
struct Arena {
    next: i64,
    capacity: usize,
    values: BTreeMap<i64, Entry>,
}
static ARENA: OnceLock<Mutex<Arena>> = OnceLock::new();
fn stop(message: &str) -> ! {
    eprintln!("TERN-R0502: {message}");
    std::process::exit(75)
}
fn arena() -> MutexGuard<'static, Arena> {
    ARENA
        .get_or_init(|| Mutex::new(Arena::default()))
        .lock()
        .unwrap_or_else(|_| stop("list runtime poisoned"))
}
fn check_kind(kind: i64) {
    if !(0..=2).contains(&kind) {
        stop("invalid List element kind")
    }
}
fn check_value(kind: i64, value: i64) {
    check_kind(kind);
    if kind == 2 && !(0..=1).contains(&value) {
        stop("invalid Bool list word")
    }
}
fn get(a: &Arena, id: i64, kind: i64) -> &Vec<i64> {
    check_kind(kind);
    &a.values
        .get(&id)
        .filter(|v| v.kind == kind)
        .unwrap_or_else(|| stop("invalid or released List handle or element kind mismatch"))
        .vector
}
fn get_mut(a: &mut Arena, id: i64, kind: i64) -> &mut Vec<i64> {
    check_kind(kind);
    &mut a
        .values
        .get_mut(&id)
        .filter(|v| v.kind == kind)
        .unwrap_or_else(|| stop("invalid or released List handle or element kind mismatch"))
        .vector
}
fn budget(total: usize, cap: usize) {
    if cap > MAX_LIST || total > MAX_CAPACITY {
        stop("List capacity budget exceeded")
    }
}
fn index(i: i64, len: usize) -> usize {
    usize::try_from(i)
        .ok()
        .filter(|&n| n < len)
        .unwrap_or_else(|| stop("List index out of bounds"))
}
fn insert(a: &mut Arena, vector: Vec<i64>, kind: i64) -> i64 {
    check_kind(kind);
    let cap = vector.capacity();
    budget(a.capacity.saturating_add(cap), cap);
    if a.values.len() >= MAX_LIVE {
        stop("too many live List owners")
    }
    a.next = a
        .next
        .checked_sub(1)
        .unwrap_or_else(|| stop("list handle space exhausted"));
    a.capacity += cap;
    a.values.insert(a.next, Entry { kind, vector });
    a.next
}
#[no_mangle]
pub extern "C" fn tern_list_typed_list(kind: i64) -> i64 {
    insert(&mut arena(), Vec::new(), kind)
}
#[no_mangle]
pub extern "C" fn tern_list_typed_clone(kind: i64, id: i64) -> i64 {
    let mut a = arena();
    let source = get(&a, id, kind);
    if a.values.len() >= MAX_LIVE {
        stop("too many live List owners")
    }
    budget(a.capacity.saturating_add(source.len()), source.len());
    let mut vector = Vec::new();
    vector
        .try_reserve_exact(source.len())
        .unwrap_or_else(|_| stop("list allocation failed"));
    vector.extend_from_slice(source);
    insert(&mut a, vector, kind)
}
#[no_mangle]
pub extern "C" fn tern_list_typed_len(kind: i64, id: i64) -> i64 {
    get(&arena(), id, kind).len() as i64
}
#[no_mangle]
pub extern "C" fn tern_list_typed_get(kind: i64, id: i64, i: i64) -> i64 {
    let a = arena();
    let v = get(&a, id, kind);
    v[index(i, v.len())]
}
#[no_mangle]
pub extern "C" fn tern_list_typed_set(kind: i64, id: i64, i: i64, value: i64) {
    check_value(kind, value);
    let mut a = arena();
    let v = get_mut(&mut a, id, kind);
    let i = index(i, v.len());
    v[i] = value;
}
#[no_mangle]
pub extern "C" fn tern_list_typed_push(kind: i64, id: i64, value: i64) {
    check_value(kind, value);
    let mut a = arena();
    let v = get(&a, id, kind);
    if v.len() >= MAX_LIST {
        stop("List length limit exceeded")
    }
    if v.len() == v.capacity() {
        let old = v.capacity();
        let desired = old.saturating_mul(2).clamp(4, MAX_LIST);
        let total = a.capacity - old;
        budget(total.saturating_add(desired), desired);
        let v = get_mut(&mut a, id, kind);
        v.try_reserve_exact(desired - v.len())
            .unwrap_or_else(|_| stop("list allocation failed"));
        budget(total.saturating_add(v.capacity()), v.capacity());
        a.capacity = total + v.capacity();
    }
    get_mut(&mut a, id, kind).push(value);
}
#[no_mangle]
pub extern "C" fn tern_list_typed_pop(kind: i64, id: i64) -> i64 {
    get_mut(&mut arena(), id, kind)
        .pop()
        .unwrap_or_else(|| stop("cannot pop empty List"))
}
#[no_mangle]
pub extern "C" fn tern_list_typed_clear(kind: i64, id: i64) {
    let mut a = arena();
    let v = get_mut(&mut a, id, kind);
    let capacity = v.capacity();
    *v = Vec::new();
    a.capacity -= capacity;
}
#[no_mangle]
pub extern "C" fn tern_list_live() -> i64 {
    arena().values.len() as i64
}
#[no_mangle]
pub extern "C" fn tern_list_typed_drop(kind: i64, id: i64) {
    check_kind(kind);
    if id == 0 {
        return;
    }
    let mut a = arena();
    get(&a, id, kind);
    let v = a
        .values
        .remove(&id)
        .unwrap_or_else(|| stop("invalid or released List handle"));
    a.capacity -= v.vector.capacity();
}

#[no_mangle]
pub extern "C" fn tern_list_list() -> i64 {
    tern_list_typed_list(0)
}

#[no_mangle]
pub extern "C" fn tern_list_clone(id: i64) -> i64 {
    tern_list_typed_clone(0, id)
}

#[no_mangle]
pub extern "C" fn tern_list_len(id: i64) -> i64 {
    tern_list_typed_len(0, id)
}

#[no_mangle]
pub extern "C" fn tern_list_get(id: i64, i: i64) -> i64 {
    tern_list_typed_get(0, id, i)
}

#[no_mangle]
pub extern "C" fn tern_list_set(id: i64, i: i64, value: i64) {
    tern_list_typed_set(0, id, i, value)
}

#[no_mangle]
pub extern "C" fn tern_list_push(id: i64, value: i64) {
    tern_list_typed_push(0, id, value)
}

#[no_mangle]
pub extern "C" fn tern_list_pop(id: i64) -> i64 {
    tern_list_typed_pop(0, id)
}

#[no_mangle]
pub extern "C" fn tern_list_clear(id: i64) {
    tern_list_typed_clear(0, id)
}

#[no_mangle]
pub extern "C" fn tern_list_drop(id: i64) {
    tern_list_typed_drop(0, id)
}
