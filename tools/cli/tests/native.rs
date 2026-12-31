use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};
static SEQ: AtomicUsize = AtomicUsize::new(0);
struct Case(PathBuf);
impl Case {
    fn new(code: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "tern-test-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("main.tern"), code).unwrap();
        Self(dir)
    }
    fn call(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_ternscript"))
            .args(args)
            .current_dir(&self.0)
            .output()
            .unwrap()
    }
    fn run(&self, expected: &str) {
        let r = self.call(&["run"]);
        assert!(r.status.success(), "{:?}", r);
        let actual = String::from_utf8(r.stdout).unwrap();
        let actual = if cfg!(windows) {
            actual.replace("\r\n", "\n")
        } else {
            actual
        };
        assert_eq!(actual, expected);
    }
    fn error(&self, code: &str) {
        let r = self.call(&["check", "--format", "json"]);
        assert!(!r.status.success());
        assert!(String::from_utf8(r.stdout).unwrap().contains(code));
    }
}
impl Drop for Case {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn hello() {
    Case::new("print(\"Hello, World!\")\n").run("Hello, World!\n");
}
#[test]
fn infer_function() {
    Case::new("fn add(a,b)=a+b\nprint(add(10,20))").run("30\n");
}
#[test]
fn explicit_types() {
    Case::new("fn add(a:Int,b:Int)->Int=a+b\nprint(add(10,20))").run("30\n");
}
#[test]
fn unicode() {
    Case::new(
        "let nama=\"Halo, dunia 🌊\"\nfn jumlah(α:Int, β:Int)=α+β\nprint(nama)\nprint(jumlah(1,2))",
    )
    .run("Halo, dunia 🌊\n3\n");
}
#[test]
fn mutable_loop() {
    Case::new("var n=0\nfor i in 0..10 {\n n+=i\n}\nwhile n < 50 {n+=1}\nprint(n)").run("50\n");
}
#[test]
fn range_empty() {
    Case::new("for i in 3..2 {print(i)}\nprint(99)").run("99\n");
}
#[test]
fn conditional_return() {
    Case::new("fn sign(x:Int)->Int{\nif x < 0 {return -1} else {return 1}\n}\nprint(sign(-2))\nprint(sign(2))").run("-1\n1\n");
}
#[test]
fn recursive_factorial() {
    Case::new("fn fact(n:Int)->Int{\nif n <= 1 {return 1}\nreturn n*fact(n-1)\n}\nprint(fact(6))")
        .run("720\n");
}
#[test]
fn interpolation() {
    Case::new("let name=\"Dana\"\nlet n=4\nprint(\"Hello {name}: {n} {{ok}}\")")
        .run("Hello Dana: 4 {ok}\n");
}
#[test]
fn string_format_safe() {
    Case::new("print(\"%n %s %lld\")").run("%n %s %lld\n");
}
#[test]
fn equality() {
    Case::new("print(\"a\"==\"a\")\nprint(\"a\"!=\"b\")\nprint(true!=false)")
        .run("true\ntrue\ntrue\n");
}
#[test]
fn float() {
    Case::new("const PI=3.125\nprint(PI*2.0)\nprint(-2.5+1.0)").run("6.25\n-1.5\n");
}
#[test]
fn multiline() {
    Case::new("print(1\n+ 2 *\n3)").run("7\n");
}
#[test]
fn short_circuit() {
    Case::new("print(false && (1/0 == 1))\nprint(true || (1/0==0))").run("false\ntrue\n");
}
#[test]
fn short_circuit_side_effects() {
    Case::new("fn side()->Bool {\nprint(42)\nreturn true\n}\nprint(false && side())\nprint(true && side())").run("false\n42\ntrue\n");
}
#[test]
fn signed_min() {
    Case::new("print(-9223372036854775808 + 1)").run("-9223372036854775807\n");
}
#[test]
fn explicit_main() {
    Case::new("fn main(){print(\"main\")}").run("main\n");
}
#[test]
fn native_file() {
    let c = Case::new("print(42)");
    let name = if cfg!(windows) { "out.exe" } else { "out" };
    let r = c.call(&["build", "--profile", "size", "-o", name]);
    assert!(r.status.success(), "{:?}", r);
    let b = fs::read(c.0.join(name)).unwrap();
    if cfg!(windows) {
        assert!(b.starts_with(b"MZ"));
    } else {
        assert!(b.starts_with(b"\x7fELF"));
    }
    let r = Command::new(c.0.join(name)).output().unwrap();
    assert!(r.status.success(), "{r:?}");
    let actual = String::from_utf8(r.stdout).unwrap();
    assert_eq!(
        if cfg!(windows) {
            actual.replace("\r\n", "\n")
        } else {
            actual
        },
        "42\n"
    );
}
#[test]
fn overflow_all_profiles() {
    for profile in ["debug", "release", "size"] {
        for src in [
            "print(9223372036854775807 + 1)",
            "print(-9223372036854775808 / -1)",
            "print(1/0)",
            "print(-9223372036854775808 - 1)",
            "print(9223372036854775807 * 2)",
            "print(2%0)",
            "let x=-9223372036854775808\nprint(-x)",
        ] {
            let r = Case::new(src).call(&["run", "--profile", profile]);
            assert_eq!(r.status.code(), Some(70), "{src}: {r:?}");
            assert!(String::from_utf8(r.stderr).unwrap().contains("TERN-R0001"));
        }
    }
}
#[test]
fn immutable() {
    Case::new("let x=1\nx=2").error("TERN-E0206");
}
#[test]
fn unknown() {
    Case::new("print(a)").error("TERN-E0202");
}
#[test]
fn mismatch() {
    Case::new("let x:Int=\"x\"").error("TERN-E0201");
}
#[test]
fn no_lossy_conversion() {
    Case::new("print(1+2.0)").error("TERN-E0201");
}
#[test]
fn no_shadow() {
    Case::new("let x=1\nif true{let x=2}").error("TERN-E0203");
}
#[test]
fn arity() {
    Case::new("fn f(a:Int)=a\nprint(f())").error("TERN-E0204");
}
#[test]
fn ambiguous() {
    Case::new("fn f(a)=a").error("TERN-E0207");
}
#[test]
fn missing_return() {
    Case::new("fn f(a:Bool)->Int{if a{return 1}}").error("TERN-E0201");
}
#[test]
fn two_entries() {
    Case::new("fn main(){}\nprint(1)").error("TERN-E0205");
}
#[test]
fn unreachable() {
    Case::new("fn f()->Int{\nreturn 1\nprint(1)\n}").error("TERN-E0205");
}
#[test]
fn malformed() {
    Case::new("print(1;2)").error("TERN-E0001");
}
#[test]
fn out_of_range() {
    Case::new("print(9223372036854775808)").error("TERN-E0002");
}
#[test]
fn invalid_condition() {
    Case::new("if 1 {print(1)}").error("TERN-E0201");
}
#[test]
fn const_initializer() {
    Case::new("fn f()=1\nconst x=f()").error("TERN-E0208");
}
#[test]
fn file_not_clobbered() {
    let c = Case::new("print(9)");
    assert!(!c.call(&["build", "-o", "main.tern"]).status.success());
    assert_eq!(
        fs::read_to_string(c.0.join("main.tern")).unwrap(),
        "print(9)"
    );
}
#[test]
fn module_import_rejected() {
    Case::new("use std.net").error("TERN-E0401");
}
#[test]
fn braces_error() {
    Case::new("if true {print(1)").error("TERN-E0101");
}
#[test]
fn array_values() {
    Case::new("var a=[10,20,30]\nlet b=a\na[1]=5\nprint(a[1])\nprint(b[1])\nprint(len(a))")
        .run("5\n20\n3\n");
}
#[test]
fn array_arguments_return() {
    Case::new("fn copy(a:Array<Int,2>)->Array<Int,2>{var b=a\nb[0]=9\nreturn b}\nlet a=[1,2]\nlet b=copy(a)\nprint(a[0])\nprint(b[0])").run("1\n9\n");
}
#[test]
fn each_snapshot() {
    Case::new("var a=[1,2,3]\nfor n in a{\nprint(n)\na[1]=99\n}\nprint(a[1])").run("1\n2\n3\n99\n");
}
#[test]
fn typed_empty() {
    Case::new("let a:Array<Int,0> = []\nprint(len(a))\nfor i in a{print(i)}").run("0\n");
}
#[test]
fn struct_copy() {
    Case::new("struct User {name:String,age:Int}\nfn birthday(u:User)->User{var b=u\nb.age=b.age+1\nreturn b}\nlet u=User(age:20,name:\"Dana\")\nlet b=birthday(u)\nprint(u.age)\nprint(b.age)\nprint(b.name)").run("20\n21\nDana\n");
}
#[test]
fn array_bounds() {
    for p in ["debug", "release", "size"] {
        for src in [
            "let a=[1,2]\nprint(a[2])",
            "let a=[1]\nprint(a[-1])",
            "var a=[1]\na[1]=6",
            "let a:Array<Int,0> = []\nprint(a[0])",
        ] {
            let r = Case::new(src).call(&["run", "--profile", p]);
            assert_eq!(r.status.code(), Some(71), "{r:?}");
            assert!(String::from_utf8(r.stderr).unwrap().contains("TERN-R0002"));
        }
    }
}
#[test]
fn array_type_mismatch() {
    Case::new("let a=[1,true]").error("TERN-E0201");
}
#[test]
fn array_len_mismatch() {
    Case::new("let a:Array<Int,3> = [1,2]").error("TERN-E0201");
}
#[test]
fn array_immutable() {
    Case::new("let a=[1]\na[0]=2").error("TERN-E0206");
}
#[test]
fn array_bad_index() {
    Case::new("let a=[1]\nprint(a[true])").error("TERN-E0201");
}
#[test]
fn record_unknown_field() {
    Case::new("struct A {x:Int}\nlet a=A(x:1)\nprint(a.y)").error("TERN-E0202");
}
#[test]
fn record_immutable() {
    Case::new("struct A {x:Int}\nlet a=A(x:1)\na.x=2").error("TERN-E0206");
}
#[test]
fn record_missing_field() {
    Case::new("struct A {x:Int,y:Int}\nlet a=A(x:1)").error("TERN-E0204");
}
#[test]
fn record_duplicate_field() {
    Case::new("struct A {x:Int,y:Int}\nlet a=A(x:1,x:2)").error("TERN-E0203");
}
#[test]
fn record_type_mismatch() {
    Case::new("struct A {x:Int}\nlet a=A(x:false)").error("TERN-E0201");
}
#[test]
fn math() {
    Case::new("use std.math as m\nlet x=100\nprint(m.sqrt(x))\nprint(m.min(4,2))\nprint(m.max(4,2))\nprint(m.abs(-4))").run("10\n2\n4\n4\n");
}
#[test]
fn import_module() {
    let c = Case::new("use util as u\nprint(u.double(21))");
    fs::write(
        c.0.join("util.tern"),
        "fn add(a:Int,b:Int)=a+b\npub fn double(x:Int)->Int=add(x,x)",
    )
    .unwrap();
    c.run("42\n");
}
#[test]
fn private_module() {
    let c = Case::new("use util\nprint(util.secret())");
    fs::write(c.0.join("util.tern"), "fn secret()=42").unwrap();
    c.error("TERN-E0401");
}
#[test]
fn cycle() {
    let c = Case::new("use util\nprint(1)");
    fs::write(c.0.join("util.tern"), "use util").unwrap();
    c.error("TERN-E0401");
}
#[test]
fn module_entry_rejected() {
    let c = Case::new("use util\nprint(1)");
    fs::write(c.0.join("util.tern"), "print(2)").unwrap();
    c.error("TERN-E0401");
}
#[test]
fn no_clobber_module() {
    let c = Case::new("use util\nprint(util.f())");
    fs::write(c.0.join("util.tern"), "pub fn f()->Int=42").unwrap();
    assert!(!c.call(&["build", "-o", "util.tern"]).status.success());
    assert_eq!(
        fs::read_to_string(c.0.join("util.tern")).unwrap(),
        "pub fn f()->Int=42"
    );
}
#[test]
fn no_module_escape() {
    #[cfg(unix)]
    {
        let c = Case::new("use util\nprint(1)");
        std::os::unix::fs::symlink("/etc/passwd", c.0.join("util.tern")).unwrap();
        c.error("TERN-E0401");
    }
}
#[test]
fn option_value() {
    Case::new("fn f(x:Int)->Option<Int>{if x>0{return Some(x)}\nreturn None()}\nmatch f(3){Some(x)=>print(x)\nNone=>print(0)}\nmatch f(0){None=>print(0)\nSome(x)=>print(x)}").run("3\n0\n");
}
#[test]
fn result_value() {
    Case::new("fn f(ok:Bool)->Result<Int,String>{if ok{return Ok(42)}\nreturn Err(\"bad\")}\nmatch f(true){Ok(x)=>print(x)\nErr(e)=>print(e)}\nmatch f(false){Ok(x)=>print(x)\nErr(e)=>print(e)}").run("42\nbad\n");
}
#[test]
fn match_returns() {
    Case::new("fn f(r:Result<Int,Bool>)->Int{match r{Ok(x)=>return x\nErr(_)=>return -1}}\nlet r:Result<Int,Bool> = Err(true)\nprint(f(r))").run("-1\n");
}
#[test]
fn match_exhaustive() {
    Case::new("match Some(1){Some(x)=>print(x)}").error("TERN-E0210");
}
#[test]
fn match_duplicates() {
    Case::new("match Some(1){Some(a)=>print(a)\nSome(b)=>print(b)}").error("TERN-E0210");
}
#[test]
fn match_wrong_family() {
    Case::new("match Some(1){Ok(x)=>print(x)\nErr(e)=>print(e)}").error("TERN-E0201");
}
#[test]
fn option_ambiguous() {
    Case::new("let x=None()").error("TERN-E0207");
}
#[test]
fn result_ambiguous() {
    Case::new("let x=Ok(1)").error("TERN-E0207");
}
#[test]
fn option_mismatch() {
    Case::new("let x:Option<Int> = Some(false)").error("TERN-E0201");
}
#[test]
fn result_mismatch() {
    Case::new("let x:Result<Int,String> = Err(1)").error("TERN-E0201");
}
#[test]
fn match_binding_scope() {
    Case::new("match Some(1){Some(x)=>print(x)\nNone=>print(0)}\nprint(x)").error("TERN-E0202");
}
#[test]
fn match_binding_immutable() {
    Case::new("match Some(1){Some(x)=>{x=2}\nNone=>print(0)}").error("TERN-E0206");
}
#[test]
fn adt_copy() {
    Case::new("var a:Option<Int> = Some(1)\nlet b=a\na=None()\nmatch b {Some(x)=>print(x)\nNone=>print(0)}\nmatch a {Some(x)=>print(x)\nNone=>print(0)}").run("1\n0\n");
}
#[test]
fn manifest_default_deny() {
    Case::new("use std.http\nprint(http.serve(8088,\"x\",1))").error("TERN-E0403");
}
#[test]
fn manifest_db_deny() {
    Case::new("use std.db\nprint(db.query(\"SELECT 1\"))").error("TERN-E0403");
}
#[test]
fn manifest_bad_port() {
    let c = Case::new("use std.http\nprint(http.serve(8088,\"x\",1))");
    fs::write(
        c.0.join("ternscript.toml"),
        "[permissions]\nnetwork_listen=[\"127.0.0.1:9090\"]",
    )
    .unwrap();
    c.error("TERN-E0403");
}
#[test]
fn manifest_check_allowed() {
    let c = Case::new("use std.http\nprint(http.serve(8088,\"x\",1))");
    fs::write(
        c.0.join("ternscript.toml"),
        "[permissions]\nnetwork_listen=[\"127.0.0.1:8088\"]",
    )
    .unwrap();
    // Windows now accepts the bounded HTTP backend with an exact grant.
    // Native bind/run and grant denials are covered separately by the backend CI.
    assert!(c.call(&["check"]).status.success());
}
#[test]
fn manifest_typo_fails() {
    let c = Case::new("print(1)");
    fs::write(
        c.0.join("ternscript.toml"),
        "[permissions]\ndatabse_memory=true",
    )
    .unwrap();
    c.error("TERN-E0403");
}
#[test]
fn effects_transitive() {
    let c =
        Case::new("use std.db\nfn b()->Int=db.query(\"SELECT 1\")\nfn a()->Int=b()\nprint(a())");
    fs::write(
        c.0.join("ternscript.toml"),
        "[permissions]\ndatabase_memory=true",
    )
    .unwrap();
    let r = c.call(&["context", "--format", "json"]);
    assert!(r.status.success(), "{r:?}");
    assert!(String::from_utf8(r.stdout)
        .unwrap()
        .contains("\"name\":\"a\",\"effects\":[\"database.memory\"]"));
}
#[test]
fn owning_move() {
    Case::new("fn pass(x:Owned<Int>)->Owned<Int>{return move(x)}\nvar a=own(5)\nlet b=pass(move(a))\nprint(read(b))\na=own(9)\nprint(read(a))").run("5\n9\n");
}
#[test]
fn mutable_loan() {
    Case::new("var a=own(2)\nborrow mut a as b {write(b,read(b)+3)}\nprint(read(a))").run("5\n");
}
#[test]
fn immutable_loan() {
    Case::new("let a=own(\"hello\")\nborrow a as b {print(read(b))}\nprint(read(a))")
        .run("hello\nhello\n");
}
#[test]
fn reject_copy_owner() {
    Case::new("let a=own(1)\nlet b=a").error("TERN-E0212");
}
#[test]
fn reject_moved_read() {
    Case::new("let a=own(1)\nlet b=move(a)\nprint(read(a))").error("TERN-E0212");
}
#[test]
fn reject_double_move() {
    Case::new("let a=own(1)\nlet b=move(a)\nlet c=move(a)").error("TERN-E0212");
}
#[test]
fn reject_frozen_read() {
    Case::new("var a=own(1)\nborrow mut a as b {print(read(a))}").error("TERN-E0212");
}
#[test]
fn reject_frozen_write() {
    Case::new("var a=own(1)\nborrow a as b {write(a,2)}").error("TERN-E0212");
}
#[test]
fn reject_move_loan() {
    Case::new("var a=own(1)\nborrow a as b {let c=move(b)}").error("TERN-E0211");
}
#[test]
fn reject_loan_escape() {
    Case::new("fn f(a)=a\nvar a=own(1)\nborrow a as b {let c=f(b)}").error("TERN-E0212");
}
#[test]
fn reject_write_immutable_loan() {
    Case::new("var a=own(1)\nborrow a as b {write(b,2)}").error("TERN-E0206");
}
#[test]
fn reject_mut_borrow_immutable_owner() {
    Case::new("let a=own(1)\nborrow mut a as b {write(b,2)}").error("TERN-E0206");
}
#[test]
fn reject_loan_after_scope() {
    Case::new("let a=own(1)\nborrow a as b {print(read(b))}\nprint(read(b))").error("TERN-E0202");
}
#[test]
fn reject_conditional_move() {
    Case::new("let a=own(1)\nif true {let b=move(a)}\nprint(read(a))").error("TERN-E0212");
}
#[test]
fn reject_loop_move() {
    Case::new("let a=own(1)\nfor n in 0..2 {let b=move(a)}").error("TERN-E0212");
}
#[test]
fn loop_reinit_owner() {
    Case::new("var a=own(1)\nfor n in 0..2 {let b=move(a)\na=own(read(b)+1)}\nprint(read(a))")
        .run("3\n");
}
#[test]
fn conditional_reinit_owner() {
    Case::new("var a=own(1)\nif true {let b=move(a)}\na=own(8)\nprint(read(a))").run("8\n");
}
#[test]
fn reject_nested_borrow() {
    Case::new("var a=own(1)\nborrow a as b {borrow a as c {print(read(c))}}").error("TERN-E0212");
}
#[test]
fn reject_short_circuit_move() {
    Case::new("fn drop_owner(a:Owned<Int>)->Bool{return true}\nlet a=own(1)\nlet x=false&&drop_owner(move(a))\nprint(read(a))").error("TERN-E0212");
}
#[test]
fn route_bad_handler() {
    let c = Case::new("use std.http\nfn f()->Int=1\nprint(http.serve_route(8088,\"/test\",f,1))");
    fs::write(
        c.0.join("ternscript.toml"),
        "[permissions]\nnetwork_listen=[\"127.0.0.1:8088\"]",
    )
    .unwrap();
    c.error("TERN-E0201");
}
#[test]
fn assertion_true() {
    Case::new("assert(1==1)\nprint(3)").run("3\n");
}
#[test]
fn assertion_false() {
    let r = Case::new("assert(false)").call(&["run"]);
    assert_eq!(r.status.code(), Some(73));
    assert!(String::from_utf8(r.stderr).unwrap().contains("TERN-R0003"));
}
#[test]
fn assertion_type() {
    Case::new("assert(1)").error("TERN-E0201");
}
#[test]
fn task_requires_manifest() {
    Case::new("use std.task\nasync fn f(){await task.sleep(1)}\nprint(task.run(f))")
        .error("TERN-E0403");
}
#[test]
fn await_outside_async() {
    Case::new("use std.task\nawait task.sleep(1)").error("TERN-E0220");
}
#[test]
fn await_branch_lowering() {
    let c = Case::new("use std.task\nasync fn f(){if true{let a=42\nawait task.sleep(0)\nprint(a)}}\nprint(task.run(f))");
    fs::write(
        c.0.join("ternscript.toml"),
        "[permissions]\ntask_schedule=true\n",
    )
    .unwrap();
    // Cargo test in a clean checkout has not built optional release runtime
    // archives. Verify IR here; tests/test_async_branches.py independently
    // compiles and runs native binaries in every profile.
    let r = c.call(&["ir"]);
    assert!(r.status.success(), "{:?}", r);
    let ir = String::from_utf8(r.stdout).unwrap();
    assert!(ir.contains("state1:") && ir.contains("i64 1, label %state1"));
}
#[test]
fn await_branch_recv_lowering() {
    let c = Case::new("use std.task\nasync fn a(){if true{let v=await task.recv(0)\nprint(v)}}\nasync fn b(){if true{await task.send(0,42)}}\nprint(task.run(a,b))");
    fs::write(
        c.0.join("ternscript.toml"),
        "[permissions]\ntask_schedule=true\n",
    )
    .unwrap();
    let r = c.call(&["ir"]);
    assert!(r.status.success(), "{:?}", r);
    let ir = String::from_utf8(r.stdout).unwrap();
    assert!(ir.contains("state1:") && ir.contains("ret i64 -4") && ir.contains("ret i64 -3"));
}
#[test]
fn await_foreach_and_borrow_remain_rejected() {
    Case::new("use std.task\nasync fn f(){for i in [1,2]{await task.sleep(1)}}")
        .error("TERN-E0220");
    Case::new("use std.task\nasync fn f(){var x=own(1)\nborrow x as r{let n=await task.recv(0)}}")
        .error("TERN-E0220");
}
#[test]
fn await_match_lowering() {
    let c = Case::new("use std.task\nasync fn f(){match Some(42){Some(n)=>{await task.sleep(0)\nprint(n)}\nNone=>print(0)}}\nprint(task.run(f))");
    fs::write(
        c.0.join("ternscript.toml"),
        "[permissions]\ntask_schedule=true\n",
    )
    .unwrap();
    let r = c.call(&["ir"]);
    assert!(r.status.success(), "{:?}", r);
    let ir = String::from_utf8(r.stdout).unwrap();
    assert!(ir.contains("state1:") && ir.contains("i64 1, label %state1"));
}
#[test]
fn sleep_not_awaited() {
    Case::new("use std.task\nasync fn f(){task.sleep(1)}").error("TERN-E0220");
}
#[test]
fn direct_async_call_rejected() {
    Case::new("async fn f(){}\nf()").error("TERN-E0220");
}
#[test]
fn sync_task_rejected() {
    Case::new("use std.task\nfn f(){}\nprint(task.run(f))").error("TERN-E0220");
}
#[test]
fn async_arg_rejected() {
    Case::new("async fn f(a:Bool){}").error("TERN-E0220");
}
#[test]
fn async_return_rejected() {
    Case::new("async fn f()->Int=1").error("TERN-E0220");
}
#[test]
fn async_aggregate_frame_lowering() {
    let c = Case::new("use std.task\nasync fn f(){let a=[1,2]\nlet b=42\nawait task.sleep(1)\nprint(a[0]+a[1]+b)}\nprint(task.run(f))");
    fs::write(
        c.0.join("ternscript.toml"),
        "[permissions]\ntask_schedule=true\n",
    )
    .unwrap();
    let r = c.call(&["ir"]);
    assert!(r.status.success(), "{:?}", r);
    let ir = String::from_utf8(r.stdout).unwrap();
    // Header 3 words; 2-word array followed by one scalar, distinct aligned slots.
    assert!(ir.contains("ptr %frame, i64 24") && ir.contains("ptr %frame, i64 40"));
    assert!(ir.contains("{ ptr @tern_66, i64 6 }") && ir.contains("state1:"));
}
#[test]
fn async_aggregate_frame_budget() {
    let values = vec!["0"; 257].join(",");
    let src =
        format!("use std.task\nasync fn f(){{let a=[{values}]\nawait task.sleep(1)\nprint(a[0])}}");
    Case::new(&src).error("TERN-E0220");
}
#[test]
fn async_transitive_blocking_rejected() {
    Case::new("use std.db\nfn query()->Int=db.query(\"SELECT 1\")\nasync fn f(){print(query())}")
        .error("TERN-E0220");
}
#[test]
fn async_nested_group_rejected() {
    Case::new(
        "use std.task\nasync fn a(){}\nfn run()->Int=task.run(a)\nasync fn b(){print(run())}",
    )
    .error("TERN-E0220");
}
#[test]
fn async_wasm_rejected() {
    let c = Case::new("use std.task\nasync fn f(){await task.sleep(1)}\nprint(task.run(f))");
    fs::write(
        c.0.join("ternscript.toml"),
        "[permissions]\ntask_schedule=true",
    )
    .unwrap();
    let r = c.call(&["check", "--target", "wasm", "--format", "json"]);
    assert!(!r.status.success());
    assert!(String::from_utf8(r.stdout).unwrap().contains("TERN-E0402"));
}
#[test]
fn recv_type_rejected() {
    Case::new("use std.task\nasync fn f(){let x:Bool=await task.recv(0)}").error("TERN-E0201");
}
#[test]
fn api_handler_type_rejected() {
    Case::new("use std.http\nfn f(id:Bool)->Response=http.response(200,\"x\")\nprint(http.serve_api(8088,\"/x\",f,1))").error("TERN-E0201");
}
#[test]
fn api_handler_result_rejected() {
    Case::new("use std.http\nfn f(id:Int)->String=\"x\"\nprint(http.serve_api(8088,\"/x\",f,1))")
        .error("TERN-E0201");
}
#[test]
fn response_constructor_pure() {
    Case::new("use std.http\nlet r=http.json_object_int(200,\"id\",23)\nprint(1)").run("1\n");
}
#[test]
fn async_loop_lowering() {
    let c = Case::new("use std.task\nasync fn f(){var i=0\nwhile i<2{i+=1}\nfor j in 0..2{await task.sleep(0)\nprint(j)}}\nprint(task.run(f))");
    fs::write(
        c.0.join("ternscript.toml"),
        "[permissions]\ntask_schedule=true\n",
    )
    .unwrap();
    let r = c.call(&["ir"]);
    assert!(r.status.success(), "{:?}", r);
    let ir = String::from_utf8(r.stdout).unwrap();
    assert!(
        ir.contains("state1:")
            && ir.contains("state2:")
            && ir.contains("state3:")
            && ir.contains("ret i64 0")
    );
}
#[test]
fn async_sync_loop_rejected() {
    Case::new(
        "fn spin(n:Int)->Int{var i=0\nwhile i<n{i+=1}\nreturn i}\nasync fn f(){print(spin(2))}",
    )
    .error("TERN-E0220");
    Case::new(
        "use std.task\nasync fn f(){var x=own(1)\nborrow x as r{while true{print(read(r))}}}",
    )
    .error("TERN-E0220");
}
#[test]
fn async_recursive_rejected() {
    Case::new("fn f()->Int=f()\nasync fn a(){print(f())}").error("TERN-E0220");
}
#[test]
fn ui_reactive_signature_bad() {
    let c = Case::new("use std.ui\nui.state_int(\"count\",\"wrong\")");
    fs::write(c.0.join("ternscript.toml"), "[permissions]\nui_dom=true").unwrap();
    let r = c.call(&["check", "--target", "wasm", "--format", "json"]);
    assert!(!r.status.success() && String::from_utf8(r.stdout).unwrap().contains("TERN-E0201"));
}
#[test]
fn formatter_cli() {
    let c = Case::new("let x=1 // comment\nprint(x)");
    let r = c.call(&["fmt", "--check", "main.tern"]);
    assert!(!r.status.success());
    assert_eq!(
        fs::read_to_string(c.0.join("main.tern")).unwrap(),
        "let x=1 // comment\nprint(x)"
    );
    let r = c.call(&["fmt", "--write", "main.tern"]);
    if cfg!(windows) {
        // Windows intentionally permits read-only formatting, not mutation
        // until an ACL-preserving atomic writer is implemented.
        assert!(!r.status.success());
        assert!(String::from_utf8(r.stderr)
            .unwrap()
            .contains("only supports fmt --check"));
        assert_eq!(
            fs::read_to_string(c.0.join("main.tern")).unwrap(),
            "let x=1 // comment\nprint(x)"
        );
        assert!(!c.call(&["fmt", "--check", "main.tern"]).status.success());
    } else {
        assert!(r.status.success(), "{r:?}");
        assert_eq!(
            fs::read_to_string(c.0.join("main.tern")).unwrap(),
            "let x = 1  // comment\nprint(x)"
        );
        assert!(c.call(&["fmt", "--check", "main.tern"]).status.success());
    }
    c.run("1\n");
}
#[test]
fn formatter_lex_error_no_edit() {
    let c = Case::new("print(\"unterminated");
    assert!(!c.call(&["fmt", "--write", "main.tern"]).status.success());
    assert_eq!(
        fs::read_to_string(c.0.join("main.tern")).unwrap(),
        "print(\"unterminated"
    );
}
#[test]
fn lint_real_warnings() {
    let c = Case::new("use std.math\nfn unused()->Int=3\nvar a=1\nprint(a)");
    let r = c.call(&["lint", "--format", "json", "--deny-warnings"]);
    assert!(!r.status.success());
    let text = String::from_utf8(r.stdout).unwrap();
    for code in ["TERN-W0001", "TERN-W0002", "TERN-W0003"] {
        assert!(text.contains(code), "{text}");
    }
}
#[test]
fn lint_used_functions() {
    let c = Case::new("use std.math\nfn f(a:Int)->Int=math.abs(a)\nvar a=1\na+=1\nprint(f(a))");
    let r = c.call(&["lint", "--deny-warnings"]);
    assert!(r.status.success(), "{r:?}");
}
#[test]
fn no_clobber_manifest() {
    let c = Case::new("print(1)");
    fs::write(c.0.join("ternscript.toml"), "[project]\nname=\"app\"").unwrap();
    assert!(!c.call(&["build", "-o", "ternscript.toml"]).status.success());
    assert_eq!(
        fs::read_to_string(c.0.join("ternscript.toml")).unwrap(),
        "[project]\nname=\"app\""
    );
}
