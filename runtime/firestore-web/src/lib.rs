//! A single native link unit for authenticated loopback Firestore + HTTP.
//! Sharing one Rust runtime avoids duplicate std initialization/allocator
//! symbols without suppressing linker errors or importing unrelated drivers.
#[path = "../../firestore/src/lib.rs"]
pub mod firestore;
#[path = "../../http/src/lib.rs"]
pub mod http;
