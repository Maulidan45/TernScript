use std::{env, path::Path};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = env::args().collect::<Vec<_>>();
    let p = tern_compiler::modules::load_project(Path::new(&args[1]), Default::default(), None)?;
    let a = tern_compiler::semantic::analyze(&p)?;
    let wasm = args[2] == "wasm";
    let ir = tern_compiler::codegen::generate_for(&p, &a, wasm)?;
    if args.len() > 3 {
        #[cfg(all(not(windows), not(target_arch = "wasm32")))]
        tern_compiler::llvm::emit_object(&ir, Path::new(&args[3]), &args[4], wasm)?;
        #[cfg(any(windows, target_arch = "wasm32"))]
        return Err("direct LLVM artifact emission is unavailable on this target".into());
    } else {
        print!("{ir}");
    }
    Ok(())
}
