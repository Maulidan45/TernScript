use std::{
    cell::RefCell,
    env, fs, io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    process::{self, Command},
    time::{SystemTime, UNIX_EPOCH},
};
use tern_compiler::{codegen, introspection, json_string, llvm, modules, semantic};
fn help() {
    println!("TernScript {} — One Language. Every Layer.\nUsage: ternscript <run|build|check|lint|ast|symbols|context|contracts|ir|doc|audit|bench> [file.tern] [--format json] [--profile debug|release|size] [--target native|wasm] [-o output]\n       ternscript new <path> [--template basic|fullstack] [--backend-port PORT] | init [existing-directory]\n       ternscript add <local-dir> | remove <name> | update (local relock)\n       ternscript bench [file.tern] [--runs 1..100] [--warmups 0..10] [--format json]\n       ternscript doc|audit [file.tern] [--target native|wasm] [--format json]\n       ternscript build --managed [file.tern] [--target native|wasm] [--profile debug|release|size]\n       ternscript clean [PROJECT] [--dry-run]\n       ternscript ssg FILE -o NEW_DIR [--profile debug|release|size]\n       ternscript dev [PROJECT] [--port PORT] [--bounded]\n       ternscript build-app [PROJECT] -o NEW_EXECUTABLE\n       ternscript deploy [PROJECT] --target vercel|railway|docker [-o NEW_DIR]\n       ternscript db backup NAME --from DIR -o NEW_FILE | db restore NAME --from FILE --to DIR\n       ternscript test [file or directory]\n       ternscript fmt [--check|--write] [file or directory]\n       ternscript pkg add <dir> | remove <name> | list | lock | pack | install <archive>\n       ternscript pkg install-signed <archive> --manifest <file> --signature <file> --public-key-der <file> --fingerprint <pin> --version <X.Y.Z>\n       ternscript lsp (stdio)\n       ternscript doctor [--format json] | version | help | explain <error-code>\nRun accepts native application arguments after --.\nDefault input: main.tern. Native Linux x86-64 preview.",env!("CARGO_PKG_VERSION"));
}
fn fail(msg: impl std::fmt::Display) -> ! {
    eprintln!("{msg}");
    exit_clean(1)
}
fn diagnostic(file: &Path, e: tern_compiler::Error, json: bool) -> ! {
    if json {
        println!("{{\"code\":{},\"severity\":\"error\",\"file\":{},\"line\":{},\"column\":{},\"message\":{}}}",json_string(e.code),json_string(&file.display().to_string()),e.line,e.column,json_string(&e.message));
    } else {
        eprintln!("{}:{e}", file.display());
    }
    exit_clean(1)
}
fn unwrap<T>(r: io::Result<T>) -> T {
    r.unwrap_or_else(|e| fail(e))
}
#[derive(Clone)]
struct TempEntry {
    path: PathBuf,
    dev: u64,
    ino: u64,
    uid: u32,
}
thread_local! {static ACTIVE_TEMP:RefCell<Vec<TempEntry>>=const{RefCell::new(Vec::new())};}
fn cleanup_temp(entry: &TempEntry) {
    // Delete only the exact private directory that this process created.
    // A replaced path (including a symlink) is never adopted for cleanup.
    if let Ok(m) = fs::symlink_metadata(&entry.path) {
        if m.is_dir()
            && m.dev() == entry.dev
            && m.ino() == entry.ino
            && m.uid() == entry.uid
            && m.mode() & 0o7777 == 0o700
        {
            let _ = fs::remove_dir_all(&entry.path);
        }
    }
}
fn exit_clean(code: i32) -> ! {
    ACTIVE_TEMP.with(|active| {
        for entry in active.borrow_mut().drain(..).rev() {
            cleanup_temp(&entry)
        }
    });
    process::exit(code)
}
struct Temp(PathBuf, TempEntry);
impl Temp {
    fn new() -> io::Result<Self> {
        let parent = fs::canonicalize(env::temp_dir())?;
        for i in 0..100 {
            let p = parent.join(format!(
                "tern-{}-{}-{i}",
                process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos()
            ));
            let mut d = fs::DirBuilder::new();
            {
                use std::os::unix::fs::DirBuilderExt;
                d.mode(0o700);
            }
            match d.create(&p) {
                Ok(()) => {
                    let m = fs::symlink_metadata(&p)?;
                    if !m.is_dir()
                        || m.uid() != unsafe { libc::geteuid() }
                        || m.mode() & 0o7777 != 0o700
                    {
                        return Err(io::Error::other("unsafe private temp dir"));
                    }
                    let entry = TempEntry {
                        path: p.clone(),
                        dev: m.dev(),
                        ino: m.ino(),
                        uid: m.uid(),
                    };
                    ACTIVE_TEMP.with(|active| active.borrow_mut().push(entry.clone()));
                    return Ok(Self(p, entry));
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::other("cannot create private temp dir"))
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        ACTIVE_TEMP.with(|active| {
            active
                .borrow_mut()
                .retain(|e| e.path != self.0 || e.ino != self.1.ino || e.dev != self.1.dev)
        });
        cleanup_temp(&self.1)
    }
}
fn test_command(path: PathBuf) {
    let mut files = Vec::new();
    if path.is_file() {
        files.push(path);
    } else if path.is_dir() {
        for item in unwrap(fs::read_dir(path)) {
            let item = unwrap(item);
            if unwrap(item.file_type()).is_file()
                && item.path().extension().is_some_and(|e| e == "tern")
            {
                files.push(item.path());
            }
        }
    } else {
        fail("test file or directory not found");
    }
    files.sort();
    if files.is_empty() || files.len() > 128 {
        fail("expected 1..128 .tern test files");
    }
    let exe = unwrap(env::current_exe());
    let tmp = unwrap(Temp::new());
    let total = files.len();
    let mut passed = 0;
    for (i, file) in files.iter().enumerate() {
        let bin = tmp.0.join(format!("test-{i}"));
        let build = unwrap(
            Command::new(&exe)
                .arg("build")
                .arg(file)
                .arg("-o")
                .arg(&bin)
                .status(),
        );
        if !build.success() {
            eprintln!("FAIL {} (compile)", file.display());
            continue;
        }
        let mut child = unwrap(Command::new(&bin).spawn());
        let start = std::time::Instant::now();
        let state = loop {
            if let Some(status) = unwrap(child.try_wait()) {
                break status.success();
            }
            if start.elapsed() >= std::time::Duration::from_secs(10) {
                let _ = child.kill();
                let _ = child.wait();
                eprintln!("test timed out");
                break false;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        };
        if state {
            passed += 1;
            println!("PASS {}", file.display());
        } else {
            eprintln!("FAIL {}", file.display());
        }
    }
    println!("{passed}/{total} TernScript test files passed");
    if passed != total {
        drop(tmp);
        exit_clean(1);
    }
}
fn main() {
    let mut raw = env::args_os().skip(1);
    let cmd = raw
        .next()
        .map(|a| {
            a.into_string()
                .unwrap_or_else(|_| fail("invalid UTF-8 command"))
        })
        .unwrap_or("help".into());
    let mut options = Vec::new();
    let mut app_args = Vec::new();
    while let Some(arg) = raw.next() {
        if cmd == "run" && arg == "--" {
            app_args.extend(raw);
            break;
        }
        options.push(
            arg.into_string()
                .unwrap_or_else(|_| fail("invalid UTF-8 tool argument")),
        );
    }
    let mut it = options.into_iter();
    if cmd == "help" || cmd == "--help" {
        help();
        return;
    }
    if cmd == "version" || cmd == "--version" {
        println!("ternscript {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if cmd == "doctor" {
        doctor::run(&it.collect::<Vec<_>>()).unwrap_or_else(|e| fail(e));
        return;
    }
    if cmd == "lsp" {
        if it.next().is_some() {
            fail("lsp uses stdio, no arguments");
        }
        lsp::run().unwrap_or_else(|e| fail(e));
        return;
    }
    if cmd == "pkg" {
        packages::run(it.collect()).unwrap_or_else(|e| fail(e));
        return;
    }
    if ["add", "remove", "update"].contains(&cmd.as_str()) {
        let mut args = vec![if cmd == "update" {
            "lock".to_owned()
        } else {
            cmd.clone()
        }];
        args.extend(it);
        packages::run(args).unwrap_or_else(|e| fail(e));
        return;
    }
    if cmd == "fmt" {
        if !fmt_cmd::run(it.collect()).unwrap_or_else(|e| fail(e)) {
            exit_clean(1);
        }
        return;
    }
    if cmd == "test" {
        let path = PathBuf::from(it.next().unwrap_or("tests".into()));
        if it.next().is_some() {
            fail("unexpected test argument");
        }
        test_command(path);
        return;
    }
    if cmd == "clean" {
        unwrap(managed::clean(it));
        return;
    }
    if cmd == "db" {
        #[cfg(target_os = "linux")]
        {
            unwrap(store_backup::run(it));
            return;
        }
        #[cfg(not(target_os = "linux"))]
        fail("database snapshot management requires Linux");
    }
    if cmd == "deploy" {
        let p = unwrap(deploy::run(it));
        println!("Prepared deployment bundle {} (not published)", p.display());
        return;
    }
    if cmd == "build-app" {
        let p = unwrap(dev::build_app(it));
        println!("Built standalone loopback app {}", p.display());
        return;
    }
    if cmd == "dev" {
        match dev::run(it) {
            Ok(status) if status.success() => return,
            Ok(status) => exit_clean(status.code().unwrap_or(1)),
            Err(e) => fail(format!("dev: {e}")),
        }
    }
    if cmd == "new" {
        let p = unwrap(dev_tools::new_project(it));
        println!("Created {}", p.display());
        return;
    }
    if cmd == "init" {
        let p = PathBuf::from(it.next().unwrap_or_else(|| ".".into()));
        if it.next().is_some() {
            fail("unexpected argument");
        }
        unwrap(dev_tools::scaffold(&p));
        println!("Created {}", p.display());
        return;
    }
    if cmd == "explain" {
        let code = it.next().unwrap_or_default();
        let s = match code.as_str() {
            "TERN-E0001" => "Invalid lexical token or string.",
            "TERN-E0002" => "Numeric literal is outside its representable range.",
            "TERN-E0101" => "Invalid syntax; check braces, keywords and newlines.",
            "TERN-E0102" => "Invalid print interpolation.",
            "TERN-E0200" => "Unknown or unsupported type.",
            "TERN-E0201" => "Type mismatch: no implicit numeric conversions.",
            "TERN-E0202" => "Name is not defined in the current scope.",
            "TERN-E0203" => "Duplicate or reserved declaration.",
            "TERN-E0204" => "Incorrect argument count.",
            "TERN-E0205" => "Invalid control flow or missing return.",
            "TERN-E0206" => "Immutable binding; declare it with var to assign.",
            "TERN-E0404" => "Local package lock missing, changed or invalid.",
            "TERN-E0403" => "Manifest permission missing, invalid or not supported.",
            "TERN-E0402" => "Imported capability is not supported on selected target.",
            "TERN-E0401" => "Module resolution error; verify local path, alias and exports.",
            "TERN-E0211" => "Invalid owner, move or lexical borrow operation.",
            "TERN-E0220" => "Invalid async declaration, await or structured task group.",
            "TERN-E0261" => "Unsupported or oversized recursive numeric JSON wire value.",
            "TERN-E0260" => "Recursive or oversized copyable aggregate layout.",
            "TERN-E0250" => "Frontend API site or contract grant is invalid.",
            "TERN-E0240" => "Persistent database names and migrations must use validated literals.",
            "TERN-E0230" => "Invalid typed JSON route or handler schema.",
            "TERN-E0212" => "Affine ownership violation: moved or frozen owner, copied handle, escaping loan or unconsumed Text.",
            "TERN-R0107" => "Invalid or unavailable scoped HTTP graceful-shutdown configuration.",
            "TERN-R0501" => "Text runtime resource limit or invalid/released handle.",
            "TERN-R0505" => "Invalid JSON document, path, type or limit.",
            "TERN-R0504" => "Process input denied or invalid; verify operator grant, UTF-8 and input limits.",
            "TERN-R0503" => "File input denied or invalid; verify literal manifest grant, operator allowlist and private UTF-8 file.",
            "TERN-R0502" => "List<Int> resource limit, bounds or invalid/released handle.",
            "TERN-E0210" => "Match requires each variant exactly once.",
            "TERN-E0209" => "Expected a known aggregate type; add an annotation.",
            "TERN-E0208" => "A const initializer must be a scalar literal.",
            "TERN-E0207" => "Ambiguous inference: add type annotations.",
            "TERN-E0301" => "LLVM verification or native emission failed.",
            _ => fail("unknown diagnostic code"),
        };
        println!("{code}: {s}");
        return;
    }
    if ![
        "check",
        "lint",
        "ast",
        "symbols",
        "context",
        "contracts",
        "ir",
        "run",
        "build",
        "doc",
        "audit",
        "bench",
        "ssg",
    ]
    .contains(&cmd.as_str())
    {
        fail(format!("unknown command {cmd}"));
    }
    let mut deny_warnings = false;
    let mut json = false;
    let mut wasm = false;
    let mut file = None;
    let mut output = None;
    let mut managed = false;
    let mut embed_ui: Option<PathBuf> = None;
    let mut profile = "release".to_string();
    let mut runs = 20usize;
    let mut warmups = 3usize;
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--managed" if cmd == "build" && !managed => managed = true,
            "--embed-ui" if cmd == "build" && embed_ui.is_none() => {
                embed_ui = Some(PathBuf::from(
                    it.next()
                        .unwrap_or_else(|| fail("missing embedded UI snapshot")),
                ))
            }
            "--locked" => {}
            "--deny-warnings" => deny_warnings = true,
            "--target" => {
                wasm = match it.next().as_deref() {
                    Some("native") => false,
                    Some("wasm") => true,
                    _ => fail("expected native or wasm"),
                };
            }
            "--format" => {
                if it.next().as_deref() != Some("json") {
                    fail("only --format json supported");
                }
                json = true
            }
            "--profile" => profile = it.next().unwrap_or_else(|| fail("missing profile")),
            "--runs" if cmd == "bench" => {
                runs = it
                    .next()
                    .and_then(|n| dev_tools::bounded_count(&n, 1, 100))
                    .unwrap_or_else(|| fail("bench runs must be canonical integer 1..100"))
            }
            "--warmups" if cmd == "bench" => {
                warmups = it
                    .next()
                    .and_then(|n| dev_tools::bounded_count(&n, 0, 10))
                    .unwrap_or_else(|| fail("bench warmups must be canonical integer 0..10"))
            }
            "-o" | "--output" => {
                if cmd == "ssg" && output.is_some() {
                    fail("duplicate ssg output directory");
                }
                output = Some(PathBuf::from(
                    it.next().unwrap_or_else(|| fail("missing output path")),
                ))
            }
            _ if arg.starts_with('-') => fail(format!("unknown option {arg}")),
            _ => {
                if file.replace(PathBuf::from(arg)).is_some() {
                    fail("multiple source files are not yet supported");
                }
            }
        }
    }
    if embed_ui.is_some() && (wasm || managed || cmd != "build") {
        fail("embedded UI requires a native unmanaged build");
    }
    if managed && output.is_some() {
        fail("--managed cannot be combined with -o");
    }
    if !["debug", "release", "size"].contains(&profile.as_str()) {
        fail("invalid profile");
    }
    if ["bench", "doc", "audit"].contains(&cmd.as_str()) && output.is_some() {
        fail("this command does not write an output file");
    }
    if cmd == "bench" && wasm {
        fail("bench supports native computation only");
    }
    if cmd == "ssg" {
        if wasm || json || file.is_none() {
            fail("ssg requires an explicit source, native target and new output directory");
        }
        let dest = output
            .as_ref()
            .unwrap_or_else(|| fail("ssg requires -o NEW_DIR"));
        output = Some(unwrap(ssg::destination(dest)));
    }
    let file = file.unwrap_or(PathBuf::from("main.tern"));
    let manifest = manifest::Manifest::load(&file).unwrap_or_else(|e| diagnostic(&file, e, json));
    let root = packages::root_for(&file).unwrap_or_else(|e| fail(e));
    let locked = packages::locked(&root, &manifest).unwrap_or_else(|e| {
        diagnostic(
            &file,
            tern_compiler::Error::at("TERN-E0404", tern_compiler::syntax::Span::default(), e),
            json,
        )
    });
    let verified_packages = locked.len();
    let ast =
        modules::load_project(&file, locked, None).unwrap_or_else(|e| diagnostic(&file, e, json));
    if cmd == "ast" {
        println!("{}", introspection::ast(&ast));
        return;
    }
    let mut sem = semantic::analyze(&ast).unwrap_or_else(|e| {
        let src = ast
            .sources
            .get(e.source)
            .map(|p| file.parent().unwrap_or(Path::new(".")).join(p))
            .unwrap_or_else(|| file.clone());
        diagnostic(&src, e, json)
    });
    if ((sem.http || sem.db || sem.task || sem.fs_read || sem.process_args || sem.stdin_read)
        && wasm)
        || ((sem.ui || sem.api) && !wasm)
    {
        diagnostic(
            &file,
            tern_compiler::Error::at(
                "TERN-E0402",
                tern_compiler::syntax::Span::default(),
                "std.http/std.db/std.task/std.fs/std.io require native, std.ui/std.api require wasm",
            ),
            json,
        );
    }
    let effects = tern_compiler::effects::analyze(&ast);
    manifest
        .verify(&effects)
        .unwrap_or_else(|e| diagnostic(&file, e, json));
    api_bind::bind(&root, &manifest, &ast, &mut sem).unwrap_or_else(|e| diagnostic(&file, e, json));
    if cmd == "bench" && !effects.benchmark_safe() {
        diagnostic(&file,tern_compiler::Error::at("TERN-E0403",tern_compiler::syntax::Span::default(),"bench requires native computation without I/O, network, database, tasks or UI effects"),json);
    }
    if cmd == "ssg" && !effects.benchmark_safe() {
        diagnostic(&file,tern_compiler::Error::at("TERN-E0403",tern_compiler::syntax::Span::default(),"ssg requires a native renderer without ambient input, network, database, task or UI effects"),json);
    }
    match cmd.as_str() {
        "doc" => {
            dev_tools::documentation(&ast, &sem, &effects, &manifest, wasm, json);
            return;
        }
        "audit" => {
            dev_tools::audit(
                &manifest,
                &effects,
                verified_packages,
                root.join("ternscript.toml").is_file(),
                root.join("ternscript.lock").is_file(),
                wasm,
                json,
            );
            return;
        }
        "check" => {
            println!(
                "{}",
                if json {
                    "{\"ok\":true,\"diagnostics\":[]}"
                } else {
                    "Check passed"
                }
            );
            return;
        }
        "lint" => {
            let warnings = tern_compiler::lint::analyze(&ast);
            if json {
                let details=warnings.iter().map(|w|serde_json::json!({"code":w.code,"severity":"warning","file":ast.sources.get(w.span.source),"line":w.span.line,"column":w.span.col,"message":w.message})).collect::<Vec<_>>();
                println!("{}", serde_json::json!({"warnings":details}));
            } else {
                for w in &warnings {
                    println!(
                        "{}:{}:{}: {}: {}",
                        ast.sources
                            .get(w.span.source)
                            .map(String::as_str)
                            .unwrap_or("<source>"),
                        w.span.line,
                        w.span.col,
                        w.code,
                        w.message
                    );
                }
                println!("{} warning(s)", warnings.len());
            }
            if deny_warnings && !warnings.is_empty() {
                exit_clean(1);
            }
            return;
        }
        "symbols" => {
            println!("{}", introspection::symbols(&ast, &sem));
            return;
        }
        "contracts" => {
            println!(
                "{}",
                tern_compiler::contracts::json(&sem.contracts, &ast.records)
            );
            return;
        }
        "context" => {
            println!(
                "{{\"ast\":{},\"semantic\":{},\"effects\":{},\"contracts\":{},\"text_ir\":{},\"client_api\":{},\"expression_types\":[{}]}}",
                introspection::ast(&ast),
                introspection::symbols(&ast, &sem),
                effects.json(),
                tern_compiler::contracts::json(&sem.contracts,&ast.records),
                tern_compiler::resource_ir::TextPlan::lower(&ast,&sem).unwrap_or_else(|e|diagnostic(&file,e,json)).json(),
                sem.api_metadata.as_deref().unwrap_or("null"),
                sem.expr
                    .iter()
                    .map(|t| json_string(&t.name()))
                    .collect::<Vec<_>>()
                    .join(",")
            );
            return;
        }
        _ => {}
    }
    let codegen_start = std::time::Instant::now();
    let ir = codegen::generate_with_ports(
        &ast,
        &sem,
        wasm,
        &manifest.ports.iter().copied().collect::<Vec<_>>(),
    )
    .unwrap_or_else(|e| diagnostic(&file, e, json));
    if cmd == "ir" {
        print!("{ir}");
        return;
    }
    if wasm && cmd == "run" {
        fail("build --target wasm, then run it in the browser or WebAssembly host");
    }
    let temp = unwrap(Temp::new());
    let obj = temp.0.join("program.o");
    let bin = temp.0.join("program");
    llvm::emit_object(&ir, &obj, &profile, wasm).unwrap_or_else(|e| diagnostic(&file, e, json));
    let mut cc = if wasm {
        let ld = if let Some(path) = env::var_os("TERN_WASM_LD") {
            PathBuf::from(path)
        } else {
            let result = Command::new("rustc").args(["--print", "sysroot"]).output();
            match result {
                Ok(out) if out.status.success() => {
                    PathBuf::from(String::from_utf8_lossy(&out.stdout).trim()).join(format!(
                        "lib/rustlib/{}-unknown-linux-gnu/bin/rust-lld",
                        std::env::consts::ARCH
                    ))
                }
                _ => PathBuf::from("wasm-ld"),
            }
        };
        let mut cmd = Command::new(&ld);
        if ld.file_name().is_some_and(|s| s == "rust-lld") {
            cmd.args(["-flavor", "wasm"]);
        }
        cmd.args([
            "--no-entry",
            "--export=tern_main",
            "--export-memory",
            "--gc-sections",
            "-z",
            "stack-size=1048576",
        ]);
        let imports = temp.0.join("imports.txt");
        unwrap(fs::write(&imports, "tern_print_i64\ntern_print_f64\ntern_print_str\ntern_print_bool\ntern_print_newline\ntern_strcmp\ntern_trap\ntern_bounds_trap\ntern_assert_trap\ntern_ui_set_text\ntern_ui_set_classes\ntern_ui_set_int\ntern_ui_get_int\ntern_ui_on_click\ntern_ui_on_click_int\ntern_ui_remove\ntern_ui_create\ntern_ui_state_int\ntern_ui_read_state\ntern_ui_set_state\ntern_ui_bind_int\ntern_ui_input\ntern_ui_input_int\ntern_ui_enabled\ntern_api_start\ntern_api_get_word\ntern_api_cancel\ntern_api_text_start\ntern_api_take_text\ntern_json_valid\ntern_json_exists\ntern_json_is_null\ntern_json_get_int\ntern_json_get_float\ntern_json_get_bool\ntern_json_get_text\ntern_json_size\ntern_json_quote\ntern_text_new\ntern_text_from_int\ntern_text_from_bool\ntern_text_parse_int_valid\ntern_text_parse_int_value\ntern_text_parse_float_valid\ntern_text_parse_float_value\ntern_text_parse_bool_word\ntern_text_trim\ntern_text_clone\ntern_text_bytes\ntern_text_chars\ntern_text_equals\ntern_text_append\ntern_text_print\ntern_text_live\ntern_text_drop\ntern_text_contains\ntern_text_find\ntern_text_slice\ntern_text_concat\ntern_text_append_text\ntern_text_replace\ntern_ui_input_text\ntern_ui_read_text\ntern_ui_set_text_owned\ntern_list_list\ntern_list_clone\ntern_list_len\ntern_list_get\ntern_list_set\ntern_list_push\ntern_list_pop\ntern_list_clear\ntern_list_live\ntern_list_drop\ntern_list_typed_list\ntern_list_typed_clone\ntern_list_typed_len\ntern_list_typed_get\ntern_list_typed_set\ntern_list_typed_push\ntern_list_typed_pop\ntern_list_typed_clear\ntern_list_typed_drop\n"));
        cmd.arg(format!("--allow-undefined-file={}", imports.display()));
        if sem.ui {
            cmd.arg("--export=tern_event");
            if !sem.int_events.is_empty() {
                cmd.arg("--export=tern_event_int")
                    .arg("--export=tern_event_int_count");
            }
        }
        if sem.api {
            cmd.arg("--export=tern_api_meta")
                .arg("--export=tern_api_complete");
        }
        if profile != "debug" {
            cmd.arg("--strip-all");
        }
        cmd.arg(&obj).arg("-o").arg(&bin);
        cmd
    } else {
        let mut cc = Command::new("cc");
        cc.arg("-pie")
            .arg("-Wl,--gc-sections")
            .arg("-Wl,-z,relro,-z,now")
            .arg(&obj);
        if let Some(dir) = embed_ui.as_ref() {
            if !sem.http {
                fail("embedded UI needs typed HTTP backend");
            }
            if manifest.bearer
                || manifest.tls
                || manifest.users
                || manifest.hydration
                || manifest.pg.is_some()
                || manifest.redis.is_some()
                || manifest.maria.is_some()
                || manifest.mongo.is_some()
                || manifest.firestore.is_some()
                || manifest.firestore_cloud.is_some()
            {
                fail("embedded UI requires open loopback SQLite/typed JSON scope");
            }
            let contract = tern_compiler::contracts::json(&sem.contracts, &ast.records);
            let object = temp.0.join("embedded-ui.o");
            unwrap(dev::compile_embedded_ui(dir, &contract, &object));
            cc.arg(object);
        }
        if sem.http || sem.db || sem.task || sem.text {
            let (var, filename) = if (effects.firestore() || effects.firestore_cloud()) && sem.http
            {
                ("TERN_FIRESTORE_WEB_LIB", "libtern_firestore_web.a")
            } else if effects.firestore() || effects.firestore_cloud() {
                ("TERN_FIRESTORE_LIB", "libtern_firestore.a")
            } else if effects.mongo() {
                ("TERN_MONGODB_LIB", "libtern_mongodb.a")
            } else if effects.maria() {
                ("TERN_MARIADB_LIB", "libtern_mariadb.a")
            } else if effects.redis() {
                ("TERN_REDIS_LIB", "libtern_redis.a")
            } else {
                match (sem.http, sem.db, sem.task, sem.text) {
                    (true, false, false, false) => ("TERN_HTTP_LIB", "libtern_http.a"),
                    (false, true, false, false) => ("TERN_DB_LIB", "libtern_db.a"),
                    (false, false, true, false) => ("TERN_TASK_LIB", "libtern_task.a"),
                    (false, false, false, true) => ("TERN_TEXT_LIB", "libtern_text.a"),
                    _ => ("TERN_FULL_LIB", "libtern_full.a"),
                }
            };
            let lib = env::var_os(var)
                .map(PathBuf::from)
                .unwrap_or_else(|| env::current_exe().unwrap().parent().unwrap().join(filename));
            if !lib.is_file() {
                fail(format!("optional native runtime {filename} not found; cargo build --release --workspace or set {var}"));
            }
            cc.arg(lib).args(["-lpthread", "-ldl", "-lrt"]);
        }
        cc.arg("-lm").arg("-o").arg(&bin);
        if profile != "debug" {
            cc.arg("-s");
        }
        cc
    };
    if !unwrap(cc.status()).success() {
        fail("system linker failed");
    }
    if cmd == "bench" {
        let result = dev_tools::benchmark(&bin, runs, warmups, codegen_start.elapsed(), json);
        drop(temp);
        result.unwrap_or_else(|e| fail(e));
        return;
    }
    if cmd == "ssg" {
        let dest = output.expect("ssg destination preflight");
        let result = ssg::publish(&bin, &dest);
        drop(temp);
        let count = unwrap(result);
        println!("Generated {count} static pages in {}", dest.display());
        return;
    }
    if cmd == "run" {
        let st = unwrap(Command::new(&bin).args(app_args).status());
        drop(temp);
        exit_clean(st.code().unwrap_or(1));
    }
    if managed {
        let dest = unwrap(managed::publish(&root, &file, &bin, wasm, &profile));
        println!("Built {}", dest.display());
        return;
    }
    let dest = output.unwrap_or_else(|| file.with_extension(if wasm { "wasm" } else { "" }));
    let base = file.parent().unwrap_or(Path::new("."));
    let dest_path = fs::canonicalize(&dest).ok();
    if fs::symlink_metadata(&dest).is_ok_and(|m| m.file_type().is_symlink()) {
        fail("cannot replace a symlink output");
    }
    let mut protected = vec![base.join("ternscript.toml"), base.join("ternscript.lock")];
    for src in &ast.sources {
        let source = base.join(src);
        if let Some(dir) = source.parent() {
            protected.push(dir.join("ternscript.toml"));
            protected.push(dir.join("ternscript.lock"));
        }
        protected.push(source);
    }
    for source in protected {
        let canonical = fs::canonicalize(&source).ok();
        if canonical.is_some() && canonical == dest_path {
            fail("cannot overwrite source, manifest or lock file");
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if let (Ok(a), Ok(b)) = (fs::metadata(&source), fs::metadata(&dest)) {
                if a.dev() == b.dev() && a.ino() == b.ino() {
                    fail("cannot overwrite source, manifest or lock hard link");
                }
            }
        }
    }
    let parent = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let tmp_out = parent.join(format!(
        ".tern-output-{}-{}",
        process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let mut out = unwrap(
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_out),
    );
    let result = (|| -> io::Result<()> {
        io::copy(&mut fs::File::open(&bin)?, &mut out)?;
        out.sync_all()?;
        fs::set_permissions(&tmp_out, fs::metadata(&bin)?.permissions())?;
        drop(out);
        fs::rename(&tmp_out, &dest)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp_out);
    }
    unwrap(result);
    println!("Built {}", dest.display());
}
