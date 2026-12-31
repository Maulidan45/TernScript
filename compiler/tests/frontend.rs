use tern_compiler::{codegen, semantic, syntax};
#[test]
fn spans() {
    let t = syntax::lex("// Comment\nlet α = 5\nprint(α)").unwrap();
    assert_eq!(t[1].s.line, 2);
    assert_eq!(t[2].s.col, 5);
}
#[test]
fn precedence() {
    let p = syntax::parse("print(2+3*4)").unwrap();
    let a = semantic::analyze(&p).unwrap();
    let ir = codegen::generate(&p, &a).unwrap();
    assert!(ir.contains("call i64 @tern_checked_mul(i64 3, i64 4)"));
}
#[test]
fn deterministic_ir() {
    let p = syntax::parse("fn f(a:Int)=a*2\nprint(f(3))").unwrap();
    let a = semantic::analyze(&p).unwrap();
    let b = semantic::analyze(&p).unwrap();
    assert_eq!(
        codegen::generate(&p, &a).unwrap(),
        codegen::generate(&p, &b).unwrap()
    );
}
#[test]
fn malformed_frontend_fuzz_smoke() {
    let chars = b"abc123=+-*/!{}()\n\t;:[]\"";
    let mut x = 0x12345678_u64;
    for _ in 0..5000 {
        let mut s = String::new();
        for _ in 0..(x % 80) {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
            s.push(chars[(x as usize) % chars.len()] as char);
        }
        x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
        if let Ok(p) = syntax::parse(&s) {
            let _ = semantic::analyze(&p);
        }
    }
}
#[test]
fn long_expression_rejected() {
    let s = format!("print({})", vec!["1"; 5000].join("+"));
    assert!(syntax::parse(&s).is_err());
}

#[test]
fn typed_text_resource_plan() {
    use tern_compiler::resource_ir::{TextOp, TextPlan};
    let dir = std::env::temp_dir().join(format!("tern-text-plan-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("main.tern");
    std::fs::write(&file,"use std.text\nvar t=text.new(\"hello\")\ntext.append(t,\"!\")\nlet u=move(t)\ntext.print(u)").unwrap();
    let p = tern_compiler::modules::load_project(&file, Default::default(), None).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let a = semantic::analyze(&p).unwrap();
    let plan = TextPlan::lower(&p, &a).unwrap();
    assert_eq!(plan.0.len(), 4);
    assert!(plan
        .0
        .values()
        .any(|i| i.op == TextOp::Move && i.result == syntax::Ty::Text));
    assert!(plan.json().contains("\"op\":\"append\""));
    let ir = codegen::generate(&p, &a).unwrap();
    assert!(ir.contains("call i64 @tern_text_new"));
    assert!(ir.contains("store i64 0"));
    assert_eq!(ir.matches("call void @tern_text_drop").count(), 2);
    assert_eq!(ir, codegen::generate(&p, &a).unwrap());
}

#[test]
fn windows_core_uses_crt_diagnostic_abi() {
    let p =
        syntax::parse("let n = 1234567890123\nassert(n > 0)\nlet a=[1,2,3]\nprint(a[1])").unwrap();
    let a = semantic::analyze(&p).unwrap();
    let windows = codegen::generate_windows(&p, &a).unwrap();
    let linux = codegen::generate(&p, &a).unwrap();
    assert!(windows.contains("declare i32 @_write(i32, ptr, i32)"));
    assert_eq!(windows.matches("call i32 @_write(").count(), 3);
    assert!(!windows.contains("@write("));
    assert!(linux.contains("declare i64 @write(i32, ptr, i64)"));
    assert_eq!(linux.matches("call i64 @write(").count(), 3);
    assert!(!linux.contains("@_write("));
}
#[test]
fn windows_core_denies_unported_runtime() {
    // Resolve the same standard import as the CLI before semantic analysis.
    let p = tern_compiler::modules::load(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../examples/scoped_users/main.tern")
            .as_path(),
    )
    .unwrap();
    let a = semantic::analyze(&p).unwrap();
    assert_eq!(
        codegen::generate_windows(&p, &a).unwrap_err().code,
        "TERN-E0601"
    );
}

#[test]
fn windows_core_runtime_emits_supported_abi() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples");
    for (source, symbol) in [
        ("text/main.tern", "@tern_text_new"),
        ("collections_dynamic/main.tern", "@tern_list"),
        ("collections_typed/main.tern", "@tern_list"),
        ("windows_memory_json/main.tern", "@tern_json_valid"),
        ("cli/main.tern", "@tern_io_init_args"),
        ("cli/stdin/main.tern", "@tern_io_read_stdin"),
        ("json_parser/main.tern", "@tern_json_valid"),
        ("context_tasks/main.tern", "@tern_task_run_int"),
        ("windows_task_text/main.tern", "@tern_task_run"),
    ] {
        let p = tern_compiler::modules::load(&root.join(source)).unwrap();
        let a = semantic::analyze(&p).unwrap();
        let ir = codegen::generate_windows(&p, &a).unwrap();
        assert!(ir.contains(symbol), "{source}: expected {symbol}");
        assert!(ir.contains("declare i32 @_write(i32, ptr, i32)"));
    }
    for source in [
        "file_processing/main.tern",
        "scoped_users/main.tern",
        "terndb/main.tern",
    ] {
        let p = tern_compiler::modules::load(&root.join(source)).unwrap();
        let a = semantic::analyze(&p).unwrap();
        assert_eq!(
            codegen::generate_windows(&p, &a).unwrap_err().code,
            "TERN-E0601",
            "{source}"
        );
    }
}

#[test]
fn windows_unicode_console_abi_is_target_local() {
    let chars = "print(\"Indonesia — 中文 🌊\")\nprint(42)\n";
    let p = syntax::parse(chars).unwrap();
    let a = semantic::analyze(&p).unwrap();
    let win = codegen::generate_windows(&p, &a).unwrap();
    let linux = codegen::generate(&p, &a).unwrap();
    assert!(win.contains("target triple = \"x86_64-w64-windows-gnu\""));
    assert!(win.contains("call void @tern_win_print_cstr(ptr @"));
    assert!(win.contains("call i32 (ptr, ...) @printf"));
    assert!(!linux.contains("tern_win_print_cstr"));
    assert!(!linux.contains("x86_64-w64-windows-gnu"));
}
