// Initial native Windows x64 developer CLI. Unsupported runtime capabilities
// fail closed; Linux CLI and its permissions remain unchanged.
use crate::windows_workspace::Temp;
use std::{
    env,
    ffi::{OsStr, OsString},
    fs,
    path::{Path, PathBuf},
    process::{self, Command},
};
use tern_compiler::{codegen, introspection, modules, semantic};

fn help() {
    println!("TernScript {} — Windows x64 scoped native build\nUsage: ternscript <check|ast|symbols|context|contracts|ir|build|run> [file.tern] [--target native|wasm] [--profile debug|release|size] [-o new-file]\n       ternscript new NAME [--template basic|fullstack] [--backend-port PORT] | init [.|NAME]\n       ternscript dev [PROJECT] [--port PORT] [--bounded]\n       ternscript lsp | fmt --check FILE | doctor [--format json] | version\nNative computation, memory Text/List/JSON, process input, cooperative tasks and Wasm. Build requires explicit TERN_CLANG (LLVM 19.1.7, Windows GNU toolchain); Wasm build uses separate TERN_WASM_CLANG and TERN_WASM_LD (matching LLVM 19.1.7 or WASI SDK 26/LLVM 20.1.8). Native memory, process input and task runtime uses sibling libtern_win_core_windows_x86_64.a or explicit TERN_WIN_CORE_LIB. Scoped loopback HTTP, SQLite memory/NTFS store, Redis, PostgreSQL, MariaDB, MongoDB and Firestore emulator/cloud require sibling libtern_full_windows_x86_64.a or trusted TERN_WIN_BACKEND_LIB. Unsupported native effects and mutation commands are denied. No WSL.",env!("CARGO_PKG_VERSION"));
}
fn tool(name: &str, default: Option<PathBuf>) -> Result<(PathBuf, String), String> {
    let p = env::var_os(name)
        .map(PathBuf::from)
        .or(default)
        .ok_or_else(|| format!("set {name} to an absolute trusted LLVM 19 executable"))?;
    if !p.is_absolute()
        || p.extension()
            .and_then(OsStr::to_str)
            .map(|s| s.to_ascii_lowercase())
            .as_deref()
            != Some("exe")
    {
        return Err(format!("{name} requires an absolute .exe path"));
    }
    let p = fs::canonicalize(p).map_err(|e| format!("{name}: {e}"))?;
    if !p.is_file() {
        return Err(format!("{name}: not a regular executable"));
    }
    let out = Command::new(&p)
        .arg("--version")
        .output()
        .map_err(|e| format!("{name}: {e}"))?;
    let first = String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()
        .unwrap_or("")
        .to_owned();
    let marker = if name == "TERN_WASM_LD" {
        "LLD "
    } else {
        "clang version "
    };
    let version = first
        .split_once(marker)
        .and_then(|(_, tail)| tail.split_whitespace().next());
    let allowed = if name == "TERN_CLANG" {
        version == Some("19.1.7")
    } else {
        matches!(version, Some("19.1.7" | "20.1.8"))
    };
    if !out.status.success() || !allowed {
        return Err(format!(
            "{name}: expected pinned LLVM 19.1.7 (Wasm also supports matching 20.1.8); got {first}"
        ));
    }
    Ok((p, version.expect("validated tool version").to_owned()))
}
fn bounded_command(mut command: Command) -> Result<(), String> {
    let mut child = command.spawn().map_err(|e| format!("toolchain: {e}"))?;
    let start = std::time::Instant::now();
    loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            return if status.success() {
                Ok(())
            } else {
                Err(format!("toolchain failed: {status}"))
            };
        }
        if start.elapsed() >= std::time::Duration::from_secs(120) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("toolchain timed out".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}
fn diagnostic(file: &Path, e: tern_compiler::Error, json: bool) -> String {
    if json {
        println!(
            "{}",
            serde_json::json!({"code":e.code,"severity":"error","file":file.display().to_string(),"line":e.line,"column":e.column,"message":e.message})
        );
        String::new()
    } else {
        format!("{}:{e}", file.display())
    }
}
fn text(arg: &OsStr) -> Result<&str, String> {
    arg.to_str()
        .ok_or_else(|| "invalid option encoding".to_owned())
}
fn main_result() -> Result<i32, String> {
    let mut args = env::args_os().skip(1);
    let command = args.next().unwrap_or_else(|| "help".into());
    let command = text(&command)?;
    let all: Vec<OsString> = args.collect();
    if command == "help" || command == "--help" {
        help();
        return Ok(0);
    }
    if command == "version" || command == "--version" {
        if !all.is_empty() {
            return Err("unexpected version arguments".into());
        }
        println!("ternscript {}", env!("CARGO_PKG_VERSION"));
        return Ok(0);
    }
    if command == "doctor" {
        let args = all
            .iter()
            .map(|arg| text(arg).map(str::to_owned))
            .collect::<Result<Vec<_>, _>>()?;
        crate::doctor::run(&args)?;
        return Ok(0);
    }
    if command == "lsp" {
        if !all.is_empty() {
            return Err("lsp uses stdio, no arguments".into());
        }
        crate::lsp::run().map_err(|e| e.to_string())?;
        return Ok(0);
    }
    if matches!(command, "new" | "init") {
        let args = all
            .iter()
            .map(|arg| text(arg).map(str::to_owned))
            .collect::<Result<Vec<_>, _>>()?;
        let path = crate::windows_workspace::basic_project(command, &args)?;
        println!("Created {}", path.display());
        return Ok(0);
    }
    if command == "dev" {
        let args = all
            .iter()
            .map(|arg| text(arg).map(str::to_owned))
            .collect::<Result<Vec<_>, _>>()?;
        return crate::dev::run(args.into_iter())
            .map(|s| s.code().unwrap_or(1))
            .map_err(|e| e.to_string());
    }
    if command == "fmt" {
        if all.first().and_then(|s| s.to_str()) != Some("--check") || all.len() != 2 {
            return Err("Windows preview only supports fmt --check FILE".into());
        }
        return crate::fmt_cmd::run(
            all.into_iter()
                .map(|s| {
                    s.into_string()
                        .map_err(|_| "invalid formatter argument".to_owned())
                })
                .collect::<Result<Vec<_>, _>>()?,
        )
        .map(|ok| if ok { 0 } else { 1 });
    }
    if !matches!(
        command,
        "check" | "lint" | "ast" | "symbols" | "context" | "contracts" | "ir" | "build" | "run"
    ) {
        return Err(format!(
            "TERN-E0600: {command} not yet available on Windows core preview"
        ));
    }
    let mut it = all.into_iter();
    let (mut file, mut output, mut profile, mut wasm, mut passed_target, mut passed_profile) =
        (None, None, "size".to_owned(), false, false, false);
    let (mut json, mut deny_warnings) = (false, false);
    let mut app_args = Vec::new();
    while let Some(arg) = it.next() {
        match arg.to_str() {
            Some("--") if command == "run" => {
                app_args.extend(it);
                break;
            }
            Some("--format") if !json => {
                if it.next().as_deref().and_then(OsStr::to_str) != Some("json") {
                    return Err("only --format json supported".into());
                }
                json = true;
            }
            Some("--deny-warnings") if command == "lint" && !deny_warnings => {
                deny_warnings = true;
            }
            Some("--target") if !passed_target => {
                passed_target = true;
                wasm = match it.next().as_deref().and_then(OsStr::to_str) {
                    Some("native") => false,
                    Some("wasm") => true,
                    _ => return Err("expected native or wasm".into()),
                };
            }
            Some("--profile") if !passed_profile => {
                passed_profile = true;
                profile = it
                    .next()
                    .and_then(|s| s.into_string().ok())
                    .ok_or("missing profile")?;
                if !matches!(profile.as_str(), "debug" | "release" | "size") {
                    return Err("invalid profile".into());
                }
            }
            Some("-o" | "--output") if output.is_none() && command == "build" => {
                output = Some(PathBuf::from(it.next().ok_or("missing output path")?));
            }
            Some(s) if s.starts_with('-') => return Err(format!("unknown or repeated option {s}")),
            _ if file.is_none() => {
                file = Some(PathBuf::from(arg));
            }
            _ => return Err("one source file required".into()),
        }
    }
    if command == "run" && wasm {
        return Err("build --target wasm, then run using WebAssembly host".into());
    }
    let file = file.unwrap_or_else(|| PathBuf::from("main.tern"));
    let manifest =
        crate::manifest::Manifest::load(&file).map_err(|e| diagnostic(&file, e, json))?;
    let root = crate::packages::root_for(&file)?;
    let locked = crate::packages::locked(&root, &manifest)?;
    let ast = modules::load_project(&file, locked, None).map_err(|e| diagnostic(&file, e, json))?;
    if command == "ast" {
        println!("{}", introspection::ast(&ast));
        return Ok(0);
    }
    let mut sem = semantic::analyze(&ast).map_err(|e| {
        let src = ast
            .sources
            .get(e.source)
            .map(|p| file.parent().unwrap_or(Path::new(".")).join(p))
            .unwrap_or_else(|| file.clone());
        diagnostic(&src, e, json)
    })?;
    if (wasm
        && (sem.http || sem.db || sem.task || sem.fs_read || sem.process_args || sem.stdin_read))
        || (!wasm && (sem.ui || sem.api))
    {
        return Err(diagnostic(&file, tern_compiler::Error::at(
            "TERN-E0402", tern_compiler::syntax::Span::default(),
            "std.http/std.db/std.task/std.fs/std.io require native, std.ui/std.api require wasm",
        ), json));
    }
    let effects = tern_compiler::effects::analyze(&ast);
    manifest
        .verify(&effects)
        .map_err(|e| diagnostic(&file, e, json))?;
    crate::api_bind::bind(&root, &manifest, &ast, &mut sem)
        .map_err(|e| diagnostic(&file, e, json))?;
    // Read-only introspection can describe permitted effects even when the
    // native Windows execution runtime is not ported. Check/build/run/IR
    // continue to deny these capabilities, never execute them.
    if !wasm
        && (sem.fs_read || !effects.windows_backend_supported())
        && matches!(command, "check" | "ir" | "build" | "run")
    {
        return Err(diagnostic(
            &file,
            tern_compiler::Error::at(
                "TERN-E0601",
                tern_compiler::syntax::Span::default(),
                "capability requires runtime not yet ported to this Windows target; denied",
            ),
            json,
        ));
    }
    match command {
        "check" => {
            println!(
                "{}",
                if json {
                    "{\"ok\":true,\"diagnostics\":[]}"
                } else {
                    "Check passed"
                }
            );
            return Ok(0);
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
            return Ok(if deny_warnings && !warnings.is_empty() {
                1
            } else {
                0
            });
        }
        "symbols" => {
            println!("{}", introspection::symbols(&ast, &sem));
            return Ok(0);
        }
        "contracts" => {
            println!(
                "{}",
                tern_compiler::contracts::json(&sem.contracts, &ast.records)
            );
            return Ok(0);
        }
        "context" => {
            println!(
                "{{\"ast\":{},\"semantic\":{},\"effects\":{}}}",
                introspection::ast(&ast),
                introspection::symbols(&ast, &sem),
                effects.json()
            );
            return Ok(0);
        }
        _ => {}
    }
    let ir = if wasm {
        codegen::generate_with_ports(&ast, &sem, true, &[])
    } else if sem.http || sem.db {
        codegen::generate_windows_backend(
            &ast,
            &sem,
            &manifest.ports.iter().copied().collect::<Vec<_>>(),
        )
    } else {
        codegen::generate_windows(&ast, &sem)
    }
    .map_err(|e| e.to_string())?;
    if command == "ir" {
        print!("{ir}");
        return Ok(0);
    }
    let (clang, clang_version) = tool(
        if wasm {
            "TERN_WASM_CLANG"
        } else {
            "TERN_CLANG"
        },
        None,
    )?;
    let ld = if wasm {
        let (ld, version) = tool(
            "TERN_WASM_LD",
            clang.parent().map(|p| p.join("wasm-ld.exe")),
        )?;
        if version != clang_version {
            return Err("Wasm compiler and linker must use the same pinned LLVM version".into());
        }
        Some(ld)
    } else {
        None
    };
    let temp = Temp::create().map_err(|e| format!("private workspace: {e}"))?;
    let ll = temp.file("program.ll");
    fs::write(&ll, ir).map_err(|e| e.to_string())?;
    let obj = temp.file("program.obj");
    let bin = temp.file(if wasm { "program.wasm" } else { "program.exe" });
    let opt = match profile.as_str() {
        "debug" => "-O0",
        "size" => "-Os",
        _ => "-O2",
    };
    let mut cc = Command::new(&clang);
    cc.args([
        "-x",
        "ir",
        "-c",
        // Clang's sibling temporary-object rename fails in the pinned
        // owner-only NTFS workspace. Direct output remains private until
        // successful linking and publish_new; never remove the directory pin.
        "-fno-temp-file",
        opt,
        if wasm {
            "--target=wasm32-unknown-unknown"
        } else {
            "--target=x86_64-w64-windows-gnu"
        },
    ])
    .arg(&ll)
    .arg("-o")
    .arg(&obj);
    bounded_command(cc)?;
    if let Some(ld) = ld {
        let imports = temp.file("imports.txt");
        fs::write(&imports, include_str!("wasm_imports.txt")).map_err(|e| e.to_string())?;
        let mut link = Command::new(ld);
        link.args([
            "--no-entry",
            "--export=tern_main",
            "--export-memory",
            "--gc-sections",
            "-z",
            "stack-size=1048576",
        ]);
        link.arg(format!("--allow-undefined-file={}", imports.display()));
        if sem.ui {
            link.arg("--export=tern_event");
            if !sem.int_events.is_empty() {
                link.args(["--export=tern_event_int", "--export=tern_event_int_count"]);
            }
        }
        if sem.api {
            link.args(["--export=tern_api_meta", "--export=tern_api_complete"]);
        }
        if profile != "debug" {
            link.arg("--strip-all");
        }
        link.arg(&obj).arg("-o").arg(&bin);
        bounded_command(link)?;
    } else {
        let console = temp.file("console.c");
        fs::write(&console, include_str!("windows_console.c")).map_err(|e| e.to_string())?;
        let mut link = Command::new(clang);
        link.args([
            "--target=x86_64-w64-windows-gnu",
            "-Os",
            "-fno-temp-file",
            "-ffunction-sections",
            "-fdata-sections",
            // Statically link the LLVM unwinder so generated applications
            // do not require the toolchain's libunwind.dll at runtime.
            "-static-libgcc",
            "-Wl,--gc-sections",
            "-Wl,--dynamicbase,--nxcompat,--high-entropy-va",
        ])
        .arg(&obj)
        .arg(&console);
        if sem.http
            || sem.db
            || sem.text
            || sem.list
            || sem.json_query
            || sem.task
            || sem.process_args
            || sem.stdin_read
        {
            let backend = sem.http || sem.db;
            let (key, filename) = if backend {
                ("TERN_WIN_BACKEND_LIB", "libtern_full_windows_x86_64.a")
            } else {
                ("TERN_WIN_CORE_LIB", "libtern_win_core_windows_x86_64.a")
            };
            let archive = match env::var_os(key) {
                Some(path) => {
                    let path = PathBuf::from(path);
                    if !path.is_absolute() {
                        return Err(format!("{key} must be an absolute trusted archive path"));
                    }
                    path
                }
                None => env::current_exe()
                    .map_err(|e| e.to_string())?
                    .parent()
                    .ok_or("missing compiler directory")?
                    .join(filename),
            };
            let archive = fs::canonicalize(&archive).map_err(|e| {
                format!(
                    "native runtime missing: {}: {e}. Supply trusted {key} or sibling archive.",
                    archive.display()
                )
            })?;
            if !archive.is_file() || archive.extension().and_then(OsStr::to_str) != Some("a") {
                return Err("native core runtime requires a trusted .a archive".into());
            }
            link.arg(archive).args([
                "-lkernel32",
                "-ladvapi32",
                "-lntdll",
                "-luserenv",
                "-lws2_32",
                "-ldbghelp",
            ]);
            if backend {
                link.args(["-lbcrypt", "-lcrypt32", "-lsecur32", "-lpsapi"]);
            }
        }
        link.arg("-o").arg(&bin);
        if profile != "debug" {
            link.arg("-s");
        }
        bounded_command(link)?;
    }
    if command == "run" {
        return Command::new(&bin)
            .args(app_args)
            .status()
            .map(|s| s.code().unwrap_or(1))
            .map_err(|e| e.to_string());
    }
    let dest = output.unwrap_or_else(|| file.with_extension(if wasm { "wasm" } else { "exe" }));
    let ext = dest
        .extension()
        .and_then(OsStr::to_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext != if wasm { "wasm" } else { "exe" } {
        return Err("Windows output must use .exe or .wasm".into());
    }
    crate::windows_workspace::publish_new(&bin, &dest)
        .map_err(|e| format!("output {}: {e}", dest.display()))?;
    println!("Built {}", dest.display());
    Ok(0)
}
fn main() {
    match main_result() {
        Ok(code) => process::exit(code),
        Err(e) => {
            if !e.is_empty() {
                eprintln!("{e}");
            }
            process::exit(1)
        }
    }
}
