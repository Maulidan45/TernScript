//! Read-only local capability inventory. Presence is not successful execution.
//! Do not execute a user-provided PATH entry, read environment values into the
//! report, install tools, modify files, or perform network requests.
use serde_json::{json, Value};
use std::{
    env,
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
};

fn regular(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|m| m.is_file())
}
fn executable(path: &Path) -> bool {
    let Ok(m) = fs::metadata(path) else {
        return false;
    };
    if !m.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        m.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        path.extension()
            .and_then(OsStr::to_str)
            .is_some_and(|s| s.eq_ignore_ascii_case("exe"))
    }
}
fn on_path(name: &str) -> bool {
    let Some(path) = env::var_os("PATH") else {
        return false;
    };
    let file = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    env::split_paths(&path)
        .take(256)
        .any(|p| executable(&p.join(&file)))
}
fn status(present: bool) -> &'static str {
    if present {
        "present_unverified"
    } else {
        "missing"
    }
}
fn tool(name: &str, fallback: Option<PathBuf>, require_absolute: bool) -> &'static str {
    if let Some(value) = env::var_os(name) {
        let p = PathBuf::from(value);
        if p.as_os_str().is_empty()
            || (require_absolute
                && (!p.is_absolute()
                    || !p
                        .extension()
                        .and_then(OsStr::to_str)
                        .is_some_and(|x| x.eq_ignore_ascii_case("exe"))))
        {
            return "invalid_config";
        }
        if !require_absolute && p.components().count() == 1 && !p.is_absolute() {
            return if p.to_str().is_some_and(on_path) {
                "configured_file_unverified"
            } else {
                "configured_missing"
            };
        }
        return if executable(&p) {
            "configured_file_unverified"
        } else {
            "configured_missing"
        };
    }
    fallback.map_or("not_configured", |p| status(executable(&p)))
}
fn archive(key: &str, base: Option<&Path>, name: &str, absolute: bool) -> &'static str {
    if let Some(v) = env::var_os(key) {
        let p = PathBuf::from(v);
        if p.as_os_str().is_empty()
            || (absolute && (!p.is_absolute() || p.extension() != Some(OsStr::new("a"))))
        {
            return "invalid_config";
        }
        return if regular(&p) {
            "configured_file_unverified"
        } else {
            "configured_missing"
        };
    }
    base.map_or("unknown", |p| status(regular(&p.join(name))))
}
fn inventory() -> Value {
    let exe = env::current_exe().ok();
    let base = exe.as_deref().and_then(Path::parent);
    let windows = cfg!(windows);
    let runtime = if windows {
        json!({"native_core":archive("TERN_WIN_CORE_LIB",base,"libtern_win_core_windows_x86_64.a",true),"native_backend":archive("TERN_WIN_BACKEND_LIB",base,"libtern_full_windows_x86_64.a",true)})
    } else {
        json!({
            "text_list":archive("TERN_TEXT_LIB",base,"libtern_text.a",false),
            "task":archive("TERN_TASK_LIB",base,"libtern_task.a",false),
            "http":archive("TERN_HTTP_LIB",base,"libtern_http.a",false),
            "sqlite":archive("TERN_DB_LIB",base,"libtern_db.a",false),
            "full":archive("TERN_FULL_LIB",base,"libtern_full.a",false),
            "redis":archive("TERN_REDIS_LIB",base,"libtern_redis.a",false),
            "mariadb":archive("TERN_MARIADB_LIB",base,"libtern_mariadb.a",false),
            "mongodb":archive("TERN_MONGODB_LIB",base,"libtern_mongodb.a",false),
            "firestore":archive("TERN_FIRESTORE_LIB",base,"libtern_firestore.a",false),
            "firestore_web":archive("TERN_FIRESTORE_WEB_LIB",base,"libtern_firestore_web.a",false)
        })
    };
    let tools = if windows {
        let wasm_clang = env::var_os("TERN_WASM_CLANG").map(PathBuf::from);
        let fallback = wasm_clang
            .as_deref()
            .filter(|p| p.is_absolute())
            .and_then(Path::parent)
            .map(|p| p.join("wasm-ld.exe"));
        json!({"native_linker":tool("TERN_CLANG",None,true),"wasm_compiler":tool("TERN_WASM_CLANG",None,true),"wasm_linker":tool("TERN_WASM_LD",fallback,true),"node":status(on_path("node"))})
    } else {
        let ld = if env::var_os("TERN_WASM_LD").is_some() {
            tool("TERN_WASM_LD", None, false)
        } else if on_path("rustc") {
            "rustc_sysroot_unprobed"
        } else {
            status(on_path("wasm-ld"))
        };
        json!({"native_linker":status(on_path("cc")),"wasm_linker":ld,"node":status(on_path("node"))})
    };
    json!({
        "schema":"ternscript-doctor-v1","version":env!("CARGO_PKG_VERSION"),
        "platform":{"os":env::consts::OS,"arch":env::consts::ARCH,"wsl_required":false},
        "evidence":"presence_only_no_execution",
        "capabilities":{
            "native_core":"preview",
            "wasm":"preview",
            "native_web":if windows{"preview_loopback_archive_required"}else{"development_loopback"},
            "native_database":if windows{"preview_selected_database_backend_archive_required"}else{"development"},
            "production_ready":false
        },
        "tools":tools,"runtime_archives":runtime
    })
}
pub fn run(args: &[String]) -> Result<(), String> {
    let json = match args {
        [] => false,
        [a, b] if a == "--format" && b == "json" => true,
        _ => return Err("doctor accepts no arguments or --format json".into()),
    };
    let r = inventory();
    if json {
        println!("{}", serde_json::to_string(&r).map_err(|e| e.to_string())?);
    } else {
        println!(
            "TernScript {} — capability inventory",
            env!("CARGO_PKG_VERSION")
        );
        println!("Platform: {} {}", env::consts::OS, env::consts::ARCH);
        println!("Read-only presence checks; tools were not executed.");
        for group in ["capabilities", "tools", "runtime_archives"] {
            println!("{group}:");
            if let Some(fields) = r[group].as_object() {
                for (k, v) in fields {
                    println!(
                        "  {k}: {}",
                        v.as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| v.to_string())
                    );
                }
            }
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn report_declares_scope_and_platform() {
        let x = inventory();
        assert_eq!(x["evidence"], "presence_only_no_execution");
        assert_eq!(x["platform"]["os"], env::consts::OS);
        assert_eq!(x["capabilities"]["production_ready"], false);
        if cfg!(windows) {
            assert_eq!(
                x["capabilities"]["native_web"],
                "preview_loopback_archive_required"
            )
        }
    }
    #[test]
    fn rejects_unknown_options() {
        assert!(run(&["--format".into(), "yaml".into()]).is_err());
        assert!(run(&["--install".into()]).is_err());
    }
}
