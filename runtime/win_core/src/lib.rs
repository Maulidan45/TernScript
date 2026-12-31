//! Windows native memory/process/task runtime, fused once so the
//! generated application does not link two independent Rust std archives.
#[cfg(windows)]
#[path = "../../text/src/lib.rs"]
pub mod memory;
#[cfg(windows)]
#[path = "../../task/src/lib.rs"]
pub mod task;
