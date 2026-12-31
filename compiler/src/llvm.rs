//! Isolated LLVM 19 ABI binding. Only opaque pointers owned by LLVM cross this boundary.
use crate::{syntax::Span, Error, Res};
use std::{
    ffi::{c_char, c_int, c_void, CStr, CString},
    path::Path,
    ptr,
};
type P = *mut c_void;
#[link(name = "libLLVM.so.19.1", kind = "dylib", modifiers = "+verbatim")]
extern "C" {
    fn LLVMInitializeX86TargetInfo();
    fn LLVMInitializeX86Target();
    fn LLVMInitializeX86TargetMC();
    fn LLVMInitializeX86AsmPrinter();
    fn LLVMInitializeAArch64TargetInfo();
    fn LLVMInitializeAArch64Target();
    fn LLVMInitializeAArch64TargetMC();
    fn LLVMInitializeAArch64AsmPrinter();
    fn LLVMInitializeWebAssemblyTargetInfo();
    fn LLVMInitializeWebAssemblyTarget();
    fn LLVMInitializeWebAssemblyTargetMC();
    fn LLVMInitializeWebAssemblyAsmPrinter();
    fn LLVMContextCreate() -> P;
    fn LLVMContextDispose(p: P);
    fn LLVMCreateMemoryBufferWithMemoryRangeCopy(
        p: *const c_char,
        len: usize,
        name: *const c_char,
    ) -> P;
    fn LLVMParseIRInContext(ctx: P, buf: P, m: *mut P, msg: *mut *mut c_char) -> c_int;
    fn LLVMVerifyModule(m: P, action: c_int, msg: *mut *mut c_char) -> c_int;
    fn LLVMDisposeMessage(msg: *mut c_char);
    fn LLVMDisposeModule(m: P);
    fn LLVMGetDefaultTargetTriple() -> *mut c_char;
    fn LLVMGetTargetFromTriple(
        triple: *const c_char,
        target: *mut P,
        msg: *mut *mut c_char,
    ) -> c_int;
    fn LLVMCreateTargetMachine(
        t: P,
        triple: *const c_char,
        cpu: *const c_char,
        features: *const c_char,
        opt: c_int,
        reloc: c_int,
        model: c_int,
    ) -> P;
    fn LLVMDisposeTargetMachine(m: P);
    fn LLVMSetTarget(module: P, triple: *const c_char);
    fn LLVMCreateTargetDataLayout(tm: P) -> P;
    fn LLVMSetModuleDataLayout(module: P, layout: P);
    fn LLVMDisposeTargetData(layout: P);
    fn LLVMCreatePassBuilderOptions() -> P;
    fn LLVMDisposePassBuilderOptions(opts: P);
    fn LLVMRunPasses(module: P, passes: *const c_char, tm: P, opts: P) -> P;
    fn LLVMGetErrorMessage(e: P) -> *mut c_char;
    fn LLVMDisposeErrorMessage(msg: *mut c_char);
    fn LLVMTargetMachineEmitToFile(
        tm: P,
        m: P,
        path: *mut c_char,
        kind: c_int,
        msg: *mut *mut c_char,
    ) -> c_int;
}
fn err(msg: impl Into<String>) -> Error {
    Error::at("TERN-E0301", Span::default(), msg)
}
unsafe fn take_msg(p: *mut c_char) -> String {
    if p.is_null() {
        return "unknown LLVM error".into();
    }
    let s = CStr::from_ptr(p).to_string_lossy().into_owned();
    LLVMDisposeMessage(p);
    s
}
struct Context(P);
impl Drop for Context {
    fn drop(&mut self) {
        unsafe { LLVMContextDispose(self.0) }
    }
}
struct Module(P);
impl Drop for Module {
    fn drop(&mut self) {
        unsafe { LLVMDisposeModule(self.0) }
    }
}
struct Machine(P);
impl Drop for Machine {
    fn drop(&mut self) {
        unsafe { LLVMDisposeTargetMachine(self.0) }
    }
}
pub fn emit_object(ir: &str, path: &Path, profile: &str, wasm: bool) -> Res<()> {
    let path =
        CString::new(path.as_os_str().as_encoded_bytes()).map_err(|_| err("NUL in output path"))?;
    unsafe {
        static INIT: std::sync::Once = std::sync::Once::new();
        INIT.call_once(|| {
            LLVMInitializeX86TargetInfo();
            LLVMInitializeX86Target();
            LLVMInitializeX86TargetMC();
            LLVMInitializeX86AsmPrinter();
            LLVMInitializeAArch64TargetInfo();
            LLVMInitializeAArch64Target();
            LLVMInitializeAArch64TargetMC();
            LLVMInitializeAArch64AsmPrinter();
            LLVMInitializeWebAssemblyTargetInfo();
            LLVMInitializeWebAssemblyTarget();
            LLVMInitializeWebAssemblyTargetMC();
            LLVMInitializeWebAssemblyAsmPrinter();
        });
        let ctx = Context(LLVMContextCreate());
        let buf = LLVMCreateMemoryBufferWithMemoryRangeCopy(
            ir.as_ptr().cast(),
            ir.len(),
            c"ternscript".as_ptr(),
        );
        let mut raw = ptr::null_mut();
        let mut msg = ptr::null_mut();
        if LLVMParseIRInContext(ctx.0, buf, &mut raw, &mut msg) != 0 {
            return Err(err(take_msg(msg)));
        }
        let m = Module(raw);
        if LLVMVerifyModule(m.0, 2, &mut msg) != 0 {
            return Err(err(take_msg(msg)));
        }
        if !msg.is_null() {
            LLVMDisposeMessage(msg);
        }
        msg = ptr::null_mut();
        let triple = if wasm {
            c"wasm32-unknown-unknown".to_owned()
        } else {
            let raw_triple = LLVMGetDefaultTargetTriple();
            let triple = CStr::from_ptr(raw_triple).to_owned();
            LLVMDisposeMessage(raw_triple);
            triple
        };
        let mut target = ptr::null_mut();
        if LLVMGetTargetFromTriple(triple.as_ptr(), &mut target, &mut msg) != 0 {
            return Err(err(take_msg(msg)));
        }
        let level = if profile == "debug" { 0 } else { 2 };
        let tm = Machine(LLVMCreateTargetMachine(
            target,
            triple.as_ptr(),
            c"generic".as_ptr(),
            c"".as_ptr(),
            level,
            if wasm { 0 } else { 2 },
            0,
        ));
        if tm.0.is_null() {
            return Err(err("cannot create target machine"));
        }
        LLVMSetTarget(m.0, triple.as_ptr());
        let layout = LLVMCreateTargetDataLayout(tm.0);
        LLVMSetModuleDataLayout(m.0, layout);
        LLVMDisposeTargetData(layout);
        let passes = match profile {
            "debug" => c"default<O0>",
            "size" => c"default<Os>",
            _ => c"default<O2>",
        };
        let opts = LLVMCreatePassBuilderOptions();
        let error = LLVMRunPasses(m.0, passes.as_ptr(), tm.0, opts);
        LLVMDisposePassBuilderOptions(opts);
        if !error.is_null() {
            let p = LLVMGetErrorMessage(error);
            let s = CStr::from_ptr(p).to_string_lossy().into_owned();
            LLVMDisposeErrorMessage(p);
            return Err(err(s));
        }
        if LLVMVerifyModule(m.0, 2, &mut msg) != 0 {
            return Err(err(take_msg(msg)));
        }
        if !msg.is_null() {
            LLVMDisposeMessage(msg);
        }
        msg = ptr::null_mut();
        let mut path = path.into_bytes_with_nul();
        if LLVMTargetMachineEmitToFile(tm.0, m.0, path.as_mut_ptr().cast(), 1, &mut msg) != 0 {
            return Err(err(take_msg(msg)));
        }
        Ok(())
    }
}
