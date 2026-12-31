//! Development-only cross-target proof. No claim of Windows execution.
use std::{env, path::Path};
use tern_compiler::{codegen, modules, semantic};
fn main() {
    let args = env::args_os().collect::<Vec<_>>();
    assert_eq!(args.len(), 2, "one TernScript source file");
    let p = modules::load(Path::new(&args[1])).expect("source/modules");
    let a = semantic::analyze(&p).expect("type/ownership");
    print!(
        "{}",
        codegen::generate_windows(&p, &a).expect("supported core ABI")
    );
}
