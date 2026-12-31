//! Explicit loopback-only development tooling. No network permission injection,
//! source file writes, or public deployment. Node is a dev-only dependency.
use crate::manifest::Manifest;
#[cfg(not(windows))]
use crate::Temp;
use serde_json::Value;
use std::{
    env, fs,
    io::{self, Read},
    path::{Path, PathBuf},
    process::{Command, ExitStatus},
};
const MAX_ASSET: u64 = 2 * 1024 * 1024;
const MAX_CONTRACT: u64 = 64 * 1024;
const RUNNER: &str = include_str!("dev_runner.mjs");
const MEDIA: &str = include_str!("dev_media.mjs");
const HOST: &str = include_str!("../../../targets/wasm/tern-host.mjs");
const CLIENT: &str = include_str!("../../../targets/web/contract-client.mjs");
fn error(message: impl Into<String>) -> io::Error {
    io::Error::other(message.into())
}
fn regular(path: &Path, max: u64) -> io::Result<Vec<u8>> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.file_type().is_file() || meta.len() > max || fs::canonicalize(path)? != path {
        return Err(error(format!(
            "non-regular, symlinked or oversized dev input: {}",
            path.display()
        )));
    }
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
        };
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(error("dev input reparse point"));
        }
        options
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .share_mode(FILE_SHARE_READ);
    }
    let file = options.open(path)?;
    let opened = file.metadata()?;
    if !opened.file_type().is_file() || opened.len() > max || fs::canonicalize(path)? != path {
        return Err(error("dev input changed during read"));
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        if opened.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(error("dev input changed to reparse point"));
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if opened.dev() != meta.dev() || opened.ino() != meta.ino() {
            return Err(error("dev input changed during read"));
        }
    }
    let mut bytes = Vec::new();
    file.take(max + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max {
        return Err(error("dev input size limit exceeded"));
    }
    Ok(bytes)
}
fn canonical_port(p: &str) -> Option<u16> {
    let value = p.parse::<u16>().ok().filter(|n| *n >= 1024)?;
    if value.to_string() == p {
        Some(value)
    } else {
        None
    }
}
fn build(exe: &Path, src: &Path, out: &Path, wasm: bool) -> io::Result<()> {
    let mut cmd = Command::new(exe);
    cmd.arg("build")
        .arg(src)
        .arg("--profile")
        .arg("size")
        .arg("-o")
        .arg(out);
    if wasm {
        cmd.args(["--target", "wasm"]);
    }
    if !cmd.status()?.success() {
        return Err(error("dev build failed"));
    }
    Ok(())
}
fn backend_port(contract: &Value) -> io::Result<u16> {
    if contract["schemaVersion"].as_u64() != Some(1) {
        return Err(error("unsupported dev contract version"));
    }
    let eps = contract["endpoints"]
        .as_array()
        .filter(|x| !x.is_empty() && x.len() <= 16)
        .ok_or_else(|| error("dev needs 1..16 typed endpoints"))?;
    let mut port = None;
    let mut routes = std::collections::BTreeSet::new();
    for ep in eps {
        if ep.get("hydration").is_some()
            && (ep["hydration"] != "wasm" || ep["contentType"] != "text/html")
        {
            return Err(error("unsupported hydration contract"));
        }
        if let Some(media) = ep.get("contentType") {
            match media.as_str() {
                Some("application/json") => {}
                Some("text/html")
                    if ep["method"] == "GET"
                        && ep.get("requestBody").is_some_and(Value::is_null)
                        && ep["response"] == serde_json::json!({"type":"string"}) => {}
                _ => {
                    return Err(error(
                        "unsupported dev HTML/non-JSON contract media or shape",
                    ))
                }
            }
        }
        if ep.get("authentication").is_some() || ep.get("transport").is_some() {
            return Err(error(
                "dev supports plaintext loopback typed contracts only; TLS/auth stay operator-side",
            ));
        }
        let n = ep["port"]
            .as_u64()
            .and_then(|x| u16::try_from(x).ok())
            .filter(|x| *x >= 1024)
            .ok_or_else(|| error("dev needs a static backend port"))?;
        if port.is_some_and(|x| x != n) {
            return Err(error("dev requires one backend port"));
        }
        port = Some(n);
        let m = ep["method"]
            .as_str()
            .filter(|m| matches!(*m, "GET" | "POST"))
            .ok_or_else(|| error("unsupported dev HTTP method"))?;
        let path = ep["path"]
            .as_str()
            .and_then(|p| p.strip_suffix("/{id}"))
            .filter(|p| {
                p.starts_with('/')
                    && p.len() >= 2
                    && p.len() <= 128
                    && p.split('/').skip(1).all(|part| {
                        !part.is_empty()
                            && part != "."
                            && part != ".."
                            && part
                                .bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
                    })
            })
            .ok_or_else(|| error("unsupported dev route path"))?;
        if !routes.insert((m, path)) {
            return Err(error("duplicate dev route"));
        }
        if ep["status"].as_u64() != Some(200) {
            return Err(error("unsupported dev contract response status"));
        }
    }
    port.ok_or_else(|| error("missing backend port"))
}
// A generated local-only dev config grants precisely the static loopback
// listener and named private notes store, only when the operator invokes dev.
// Any manual grant uses the existing explicit path. Other capability sets
// remain opt-in and cannot be enabled by a marker.
fn starter_settings(root: &Path, backend: u16, manifest: &Manifest) -> io::Result<bool> {
    let config = root.join(crate::fullstack::DEV_CONFIG);
    match fs::symlink_metadata(&config) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e),
        Ok(_) => {}
    }
    let value = tern_json_core::strict_value(&regular(&config, 1024)?)
        .ok_or_else(|| error("invalid tern-dev.json"))?;
    if value != serde_json::json!({"schema":1,"backend_port":backend,"store":"notes"}) {
        return Err(error(
            "tern-dev.json must match the static loopback notes starter",
        ));
    }
    let data = regular(&root.join("ternscript.toml"), MAX_ASSET)?;
    let raw: toml::Value = std::str::from_utf8(&data)
        .map_err(|_| error("invalid starter manifest UTF-8"))?
        .parse()
        .map_err(|_| error("invalid starter manifest"))?;
    let expected: toml::Value =
        format!("database_store = \"notes\"\nnetwork_listen = [\"127.0.0.1:{backend}\"]\n")
            .parse()
            .map_err(|_| error("starter config"))?;
    if raw.get("permissions") != Some(&expected)
        || manifest.store.as_deref() != Some("notes")
        || manifest.ports.len() != 1
        || !manifest.ports.contains(&backend)
    {
        return Err(error("local starter config does not grant additional permissions; remove tern-dev.json and provide explicit operator grants"));
    }
    Ok(true)
}
#[cfg(unix)]
fn starter_store(path: &Path) -> io::Result<PathBuf> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt};
    match fs::DirBuilder::new().mode(0o700).create(path) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e),
    }
    let m = fs::symlink_metadata(path)?;
    if !m.is_dir()
        || m.file_type().is_symlink()
        || m.uid() != unsafe { libc::geteuid() }
        || m.mode() & 0o7777 != 0o700
        || fs::canonicalize(path)? != path
    {
        return Err(error(
            "starter store must be the owner-private local directory (0700)",
        ));
    }
    Ok(path.to_path_buf())
}
pub fn run(mut args: impl Iterator<Item = String>) -> io::Result<ExitStatus> {
    let mut project = None;
    let mut port = None;
    let mut bounded = false;
    while let Some(arg) = args.next() {
        if arg == "--port" {
            if port.is_some() {
                return Err(error("duplicate --port"));
            }
            port = Some(
                canonical_port(&args.next().ok_or_else(|| error("missing dev port"))?)
                    .ok_or_else(|| error("dev port must be canonical 1024..65535"))?,
            );
        } else if arg == "--bounded" {
            if bounded {
                return Err(error("duplicate --bounded"));
            }
            bounded = true;
        } else if arg.starts_with('-') || project.replace(PathBuf::from(arg)).is_some() {
            return Err(error("usage: ternscript dev [PROJECT] [--port PORT] [--bounded]"));
        }
    }
    let root = fs::canonicalize(project.unwrap_or_else(|| PathBuf::from(".")))?;
    if !root.is_dir() {
        return Err(error("dev project is not a directory"));
    }
    let ui = root.join("ui");
    if fs::canonicalize(&ui)? != ui || !ui.is_dir() {
        return Err(error("dev ui must be a real project-local directory"));
    }
    let backend = root.join("server.tern");
    let frontend = ui.join("main.tern");
    for src in [
        &backend,
        &frontend,
        &root.join("ternscript.toml"),
        &ui.join("ternscript.toml"),
    ] {
        regular(src, MAX_ASSET)?;
    }
    let manifest = Manifest::load(&backend).map_err(|e| error(e.to_string()))?;
    let ui_manifest = Manifest::load(&frontend).map_err(|e| error(e.to_string()))?;
    if manifest.maria.is_some() {
        return Err(error(
            "MariaDB alpha driver is not available in dev HTTP projects",
        ));
    }
    if manifest.redis.is_some() {
        return Err(error(
            "Redis alpha driver is not available in dev HTTP projects",
        ));
    }
    if manifest.pg.is_some() {
        return Err(error(
            "PostgreSQL alpha driver is not available in dev HTTP projects",
        ));
    }
    if manifest.bearer || manifest.tls || manifest.users {
        return Err(error("dev does not proxy bearer or TLS operator listeners"));
    }
    if ui_manifest
        .api_contracts
        .values()
        .any(|a| a.file != "contracts.json")
    {
        return Err(error(
            "dev requires explicit frontend API grants referencing ui/contracts.json",
        ));
    }
    let exe = env::current_exe()?;
    let output = Command::new(&exe).arg("contracts").arg(&backend).output()?;
    if !output.status.success() {
        return Err(error(format!(
            "backend contract export failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    if output.stdout.len() as u64 > MAX_CONTRACT {
        return Err(error("dev contract too large"));
    }
    let generated: Value =
        serde_json::from_slice(&output.stdout).map_err(|e| error(e.to_string()))?;
    let stored: Value = serde_json::from_slice(&regular(&ui.join("contracts.json"), MAX_CONTRACT)?)
        .map_err(|e| error(e.to_string()))?;
    if generated != stored {
        return Err(error("stale ui/contracts.json: regenerate with ternscript contracts PROJECT/server.tern > PROJECT/ui/contracts.json"));
    }
    let backend_port = backend_port(&generated)?;
    let endpoints = generated["endpoints"]
        .as_array()
        .expect("validated endpoints");
    let hydration = endpoints.iter().any(|ep| ep["hydration"] == "wasm");
    // A hydration-only page app uses the already-rendered DOM rather than
    // JSON APIs. Empty frontend API grants are allowed only for an explicit
    // HTML-only hydration project with a frontend DOM capability.
    if ui_manifest.api_contracts.is_empty()
        && !(hydration
            && manifest.hydration
            && ui_manifest.ui
            && endpoints.iter().all(|ep| ep["contentType"] == "text/html"))
    {
        return Err(error(
            "dev requires explicit frontend API grants referencing ui/contracts.json",
        ));
    }
    if hydration && env::var("TERN_ALLOW_HYDRATE").as_deref() != Ok("loopback") {
        return Err(error(
            "explicit operator grant required: TERN_ALLOW_HYDRATE=loopback",
        ));
    }
    let no_manual = [
        "TERN_ALLOW_LISTEN",
        "TERN_ALLOW_DB_STORE",
        "TERN_DB_STORE_DIR",
    ]
    .iter()
    .all(|key| env::var_os(key).is_none());
    let starter = no_manual && starter_settings(&root, backend_port, &manifest)?;
    let port = port.unwrap_or(if starter && backend_port == 8098 {
        8099
    } else {
        8098
    });
    if port == backend_port {
        return Err(error("dev and backend ports must differ"));
    }
    let addr = format!("127.0.0.1:{backend_port}");
    let auto = starter;
    #[cfg(unix)]
    let local_store = if auto {
        Some(starter_store(&root.join(crate::fullstack::DEV_STORE))?)
    } else {
        None
    };
    #[cfg(windows)]
    let local_store = if auto {
        Some(crate::windows_workspace::DevStore::open(
            root.join(crate::fullstack::DEV_STORE),
        )?)
    } else {
        None
    };
    if !auto {
        if env::var("TERN_ALLOW_LISTEN").as_deref() != Ok(addr.as_str()) {
            return Err(error(format!(
                "explicit operator grant required: TERN_ALLOW_LISTEN={addr}"
            )));
        }
        if let Some(store) = manifest.store.as_ref() {
            if env::var("TERN_ALLOW_DB_STORE").as_deref() != Ok(store.as_str())
                || env::var_os("TERN_DB_STORE_DIR").is_none()
            {
                return Err(error(
                    "explicit TERN_ALLOW_DB_STORE and private TERN_DB_STORE_DIR required",
                ));
            }
        }
    }
    if manifest.db && env::var("TERN_ALLOW_DB").as_deref() != Ok("memory") {
        return Err(error("explicit TERN_ALLOW_DB=memory required"));
    }
    let node = env::var_os("TERN_NODE").unwrap_or_else(|| "node".into());
    #[cfg(not(windows))]
    let temp = Temp::new()?;
    #[cfg(windows)]
    let temp = crate::windows_workspace::DevTemp::create()?;
    #[cfg(not(windows))]
    let temp_path = &temp.0;
    #[cfg(windows)]
    let temp_path = &temp.path;
    let assets = temp_path.join("assets");
    #[cfg(not(windows))]
    fs::create_dir(&assets)?;
    for name in ["index.html", "style.css", "app.mjs"] {
        let src = ui.join(name);
        if name == "style.css" && !src.exists() {
            continue;
        }
        fs::write(assets.join(name), regular(&src, MAX_ASSET)?)?;
    }
    fs::write(assets.join("contracts.json"), &output.stdout)?;
    fs::write(assets.join("tern-host.mjs"), HOST)?;
    fs::write(assets.join("contract-client.mjs"), CLIENT)?;
    let backend_exe = temp_path.join(if cfg!(windows) {
        "backend.exe"
    } else {
        "backend"
    });
    build(&exe, &backend, &backend_exe, false)?;
    build(&exe, &frontend, &assets.join("app.wasm"), true)?;
    regular(&assets.join("app.wasm"), MAX_ASSET)?;
    let script = temp_path.join("dev.mjs");
    fs::write(&script, RUNNER)?;
    fs::write(temp_path.join("dev_media.mjs"), MEDIA)?;
    // Node on Windows cannot resolve a verbatim drive path as its entry module.
    // Keep the private snapshot pinned, and expose only its verified ordinary spelling.
    #[cfg(windows)]
    let (script, assets, backend_exe, gate_arg) = {
        let root = crate::windows_workspace::normal_local_disk_path(temp_path)?;
        (
            root.join("dev.mjs"),
            root.join("assets"),
            root.join("backend.exe"),
            root.join("dev.ready"),
        )
    };
    // On normal exit Temp removes only the private generated directory. Node's
    // watchdog notices an orphaned CLI and terminates only its own backend.
    let mut command = Command::new(node);
    command
        .arg(script)
        .arg(assets)
        .arg(backend_exe)
        .arg(port.to_string())
        .arg(backend_port.to_string())
        .arg(std::process::id().to_string())
        .arg(tern_json_core::page::SSR_CSP)
        .arg(tern_json_core::page::HYDRATE_CSP);
    // Only this dev invocation grants the matching loopback listener a
    // persistent lifetime. Explicit bounded mode ignores inherited grants.
    command.env_remove("TERN_HTTP_DEV_SESSION");
    if !bounded {
        command.env("TERN_HTTP_DEV_SESSION", &addr);
    }
    if let Some(store) = &local_store {
        #[cfg(unix)]
        let path = store;
        #[cfg(windows)]
        let path = &store.path;
        command
            .env("TERN_ALLOW_LISTEN", &addr)
            .env("TERN_ALLOW_DB_STORE", "notes")
            .env("TERN_DB_STORE_DIR", path);
        println!("Local development only: loopback {addr}, private notes store");
    }
    #[cfg(not(windows))]
    {
        command.status()
    }
    #[cfg(windows)]
    {
        let gate = temp_path.join("dev.ready");
        command.arg(&gate_arg);
        crate::windows_workspace::run_dev_supervisor(command, &gate)
    }
}

/// Bounded native embedded snapshot used only by `build-app` and its build
/// invocation. Fixed names and generated numeric C bytes, never raw C source.
#[cfg(not(windows))]
pub fn compile_embedded_ui(dir: &Path, expected: &str, object: &Path) -> io::Result<()> {
    let dir = fs::canonicalize(dir)?;
    if !dir.is_dir() {
        return Err(error("embedded UI needs snapshot directory"));
    }
    let contract = regular(&dir.join("contracts.json"), MAX_CONTRACT)?;
    let expected_line = format!("{expected}\n");
    if contract != expected.as_bytes() && contract != expected_line.as_bytes() {
        return Err(error("embedded UI contract must exactly match backend"));
    }
    let json: Value = serde_json::from_slice(&contract).map_err(|e| error(e.to_string()))?;
    embedded_contract(&json)?;
    let names = [
        "index.html",
        "style.css",
        "app.mjs",
        "app.wasm",
        "tern-host.mjs",
        "contract-client.mjs",
        "contracts.json",
    ];
    let mut source=String::from("#include <stdint.h>\nstruct Entry { int64_t id; const unsigned char *ptr; int64_t len; };\nextern void tern_http_register_assets(const struct Entry*, int64_t);\n");
    let mut entries = Vec::new();
    let mut total = 0usize;
    use std::fmt::Write as _;
    for (id, name) in names.iter().enumerate() {
        let path = dir.join(name);
        if id == 1
            && fs::symlink_metadata(&path).is_err_and(|e| e.kind() == io::ErrorKind::NotFound)
        {
            continue;
        }
        let bytes = regular(&path, if id == 6 { MAX_CONTRACT } else { MAX_ASSET })?;
        total = total
            .checked_add(bytes.len())
            .ok_or_else(|| error("embedded UI total overflow"))?;
        if total > 8 * 1024 * 1024
            || bytes.is_empty()
            || (id == 3 && !bytes.starts_with(b"\0asm\x01\0\0\0"))
            || (id != 3 && std::str::from_utf8(&bytes).is_err())
        {
            return Err(error("invalid or oversized embedded UI asset"));
        }
        writeln!(&mut source, "static const unsigned char a{id}[] = {{").unwrap();
        for line in bytes.chunks(24) {
            for b in line {
                write!(&mut source, "{b},").unwrap();
            }
            source.push('\n');
        }
        source.push_str("};\n");
        entries.push(format!("{{ {id}, a{id}, {} }}", bytes.len()));
    }
    writeln!(
        &mut source,
        "static const struct Entry table[] = {{ {} }};",
        entries.join(",")
    )
    .unwrap();
    writeln!(&mut source,"__attribute__((constructor)) static void setup(void) {{ tern_http_register_assets(table, {}); }}",entries.len()).unwrap();
    let c = object.with_extension("c");
    fs::write(&c, source)?;
    if !Command::new("cc")
        .args([
            "-c",
            "-Os",
            "-fPIE",
            "-ffunction-sections",
            "-fdata-sections",
        ])
        .arg(c)
        .arg("-o")
        .arg(object)
        .status()?
        .success()
    {
        return Err(error("could not compile embedded UI object"));
    }
    Ok(())
}
#[cfg(not(windows))]
fn embedded_contract(contract: &Value) -> io::Result<u16> {
    let port = backend_port(contract)?;
    if contract["endpoints"].as_array().unwrap().iter().any(|e| {
        e.get("hydration").is_some()
            || e.get("contentType")
                .is_some_and(|v| v != "application/json")
    }) {
        return Err(error(
            "embedded UI supports one open loopback typed JSON backend only",
        ));
    }
    Ok(port)
}
/// Build a native standalone loopback app using private snapshots and the
/// same generated typed client/host assets as dev. Never includes secrets,
/// database files, arbitrary paths or an unvalidated runtime object.
#[cfg(not(windows))]
pub fn build_app(mut args: impl Iterator<Item = String>) -> io::Result<PathBuf> {
    let mut project = None;
    let mut output = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-o" | "--output" if output.is_none() => {
                output = Some(PathBuf::from(
                    args.next().ok_or_else(|| error("missing app output"))?,
                ))
            }
            _ if !arg.starts_with('-') && project.is_none() => project = Some(PathBuf::from(arg)),
            _ => {
                return Err(error(
                    "usage: ternscript build-app [PROJECT] -o NEW_EXECUTABLE",
                ))
            }
        }
    }
    let root = fs::canonicalize(project.unwrap_or_else(|| PathBuf::from(".")))?;
    let out = output.ok_or_else(|| error("build-app requires -o NEW_EXECUTABLE"))?;
    // Explicit new output only; no replacing the active application's file.
    let parent = fs::canonicalize(
        out.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new(".")),
    )?;
    let dest = parent.join(out.file_name().ok_or_else(|| error("invalid app output"))?);
    if fs::symlink_metadata(&dest).is_ok() {
        return Err(error("build-app will not overwrite existing output"));
    }
    if !root.is_dir() {
        return Err(error("app root must be directory"));
    }
    let ui = root.join("ui");
    if fs::canonicalize(&ui)? != ui || !ui.is_dir() {
        return Err(error("UI must be real project-local directory"));
    }
    let backend = root.join("server.tern");
    let front = ui.join("main.tern");
    for path in [
        &backend,
        &front,
        &root.join("ternscript.toml"),
        &ui.join("ternscript.toml"),
    ] {
        regular(path, MAX_ASSET)?;
    }
    let manifest = Manifest::load(&backend).map_err(|e| error(e.to_string()))?;
    let uimanifest = Manifest::load(&front).map_err(|e| error(e.to_string()))?;
    if manifest.pg.is_some()
        || manifest.maria.is_some()
        || manifest.redis.is_some()
        || manifest.mongo.is_some()
        || manifest.firestore.is_some()
        || manifest.firestore_cloud.is_some()
        || manifest.bearer
        || manifest.tls
        || manifest.users
        || manifest.hydration
    {
        return Err(error(
            "build-app initial scope: open loopback SQLite/typed JSON only",
        ));
    }
    if uimanifest.api_contracts.is_empty()
        || uimanifest
            .api_contracts
            .values()
            .any(|a| a.file != "contracts.json")
    {
        return Err(error(
            "build-app requires explicit ui/contracts.json API grants",
        ));
    }
    let exe = env::current_exe()?;
    let generated = Command::new(&exe).arg("contracts").arg(&backend).output()?;
    if !generated.status.success() || generated.stdout.len() as u64 > MAX_CONTRACT {
        return Err(error("cannot export bounded backend contract"));
    }
    let json: Value =
        serde_json::from_slice(&generated.stdout).map_err(|e| error(e.to_string()))?;
    embedded_contract(&json)?;
    let stored: Value = serde_json::from_slice(&regular(&ui.join("contracts.json"), MAX_CONTRACT)?)
        .map_err(|e| error(e.to_string()))?;
    if json != stored {
        return Err(error("stale UI contracts; regenerate before build-app"));
    }
    let temp = Temp::new()?;
    let assets = temp.0.join("assets");
    fs::create_dir(&assets)?;
    for name in ["index.html", "style.css", "app.mjs"] {
        let path = ui.join(name);
        if name == "style.css"
            && fs::symlink_metadata(&path).is_err_and(|e| e.kind() == io::ErrorKind::NotFound)
        {
            continue;
        }
        fs::write(assets.join(name), regular(&path, MAX_ASSET)?)?;
    }
    fs::write(assets.join("contracts.json"), generated.stdout)?;
    fs::write(assets.join("tern-host.mjs"), HOST)?;
    fs::write(assets.join("contract-client.mjs"), CLIENT)?;
    build(&exe, &front, &assets.join("app.wasm"), true)?;
    let bin = temp.0.join("backend");
    if !Command::new(&exe)
        .arg("build")
        .arg(&backend)
        .args(["--profile", "size", "--embed-ui"])
        .arg(&assets)
        .arg("-o")
        .arg(&bin)
        .status()?
        .success()
    {
        return Err(error("embedded application build failed"));
    }
    // Publish from a same-directory scratch file, with a no-overwrite hard
    // link. An existing output (including one created meanwhile) is untouched.
    use std::os::unix::fs::PermissionsExt;
    let scratch = parent.join(format!(
        ".tern-app-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&scratch)?;
    let result = (|| -> io::Result<()> {
        io::copy(&mut fs::File::open(&bin)?, &mut file)?;
        file.set_permissions(fs::Permissions::from_mode(0o755))?;
        file.sync_all()?;
        fs::hard_link(&scratch, &dest)?;
        Ok(())
    })();
    let _ = fs::remove_file(&scratch);
    result?;
    Ok(dest)
}
