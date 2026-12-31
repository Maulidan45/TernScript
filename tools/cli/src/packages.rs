//! Offline single-file local package resolver and SHA-256 lock.
//! Only project-contained directories are accepted. Package snapshots verified
//! against the lock are passed into the compiler, not reopened for compilation.
use crate::{
    fmt_cmd::atomic_text,
    manifest::{valid_name, valid_version, Dependency, Manifest},
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeSet, HashMap},
    fs,
    path::{Component, Path, PathBuf},
};
use tern_compiler::modules::PackageSource;
fn hash(s: &str) -> String {
    format!("{:x}", Sha256::digest(s.as_bytes()))
}
fn read_file(p: &Path, limit: u64) -> Result<String, String> {
    let m = fs::symlink_metadata(p).map_err(|e| format!("{}: {e}", p.display()))?;
    if !m.is_file() || m.file_type().is_symlink() || m.len() > limit {
        return Err(format!("{} must be a bounded regular file", p.display()));
    }
    let s = fs::read_to_string(p).map_err(|e| e.to_string())?;
    if s.len() as u64 > limit {
        return Err("file changed beyond size limit".into());
    }
    Ok(s)
}
fn resolve_dir(root: &Path, path: &str) -> Result<PathBuf, String> {
    if path.is_empty()
        || path.contains('\\')
        || path.contains(':')
        || path
            .split('/')
            .any(|s| s.is_empty() || s == "." || s == "..")
    {
        return Err("dependency path must be a canonical project-relative directory".into());
    }
    let p = Path::new(path);
    if p.is_absolute() || p.components().any(|c| !matches!(c, Component::Normal(_))) {
        return Err("dependency path escapes project".into());
    }
    let mut dir = root.to_path_buf();
    for c in p.components() {
        dir.push(c.as_os_str());
        let m = fs::symlink_metadata(&dir).map_err(|e| e.to_string())?;
        if !m.is_dir() || m.file_type().is_symlink() {
            return Err("dependency directory cannot be a symlink".into());
        }
    }
    let canonical = fs::canonicalize(dir).map_err(|e| e.to_string())?;
    if canonical == root || !canonical.starts_with(root) {
        return Err("dependency root escape".into());
    }
    Ok(canonical)
}
struct Resolved {
    entry: Value,
    package: PackageSource,
}
fn resolve(root: &Path, name: &str, d: &Dependency) -> Result<Resolved, String> {
    let dir = resolve_dir(root, &d.path)?;
    let manifest = read_file(&dir.join("ternscript.toml"), 65536)?;
    let m = Manifest::parse(&manifest).map_err(|e| e.to_string())?;
    if m.name.as_deref() != Some(name) || m.version.as_deref() != Some(d.version.as_str()) {
        return Err(format!("dependency {name} version/name mismatch"));
    }
    if !m.dependencies.is_empty() {
        return Err("transitive package dependencies not implemented".into());
    }
    if m.has_capability_grants() {
        return Err(
            "package cannot grant its own permissions; root manifest grants required effects"
                .into(),
        );
    }
    let path = dir.join("main.tern");
    let text = read_file(&path, 1_000_000)?;
    let parsed = tern_compiler::syntax::parse(&text).map_err(|e| format!("package {name}: {e}"))?;
    if !parsed.entry.is_empty() || parsed.imports.iter().any(|i| !i.path.starts_with("std.")) {
        return Err("single-file package may only define functions/records and import supported std modules".into());
    }
    let canonical_path = fs::canonicalize(path).map_err(|e| e.to_string())?;
    Ok(Resolved {
        entry: json!({"name":name,"version":d.version,"path":d.path,"manifest_sha256":hash(&manifest),"source_sha256":hash(&text)}),
        package: PackageSource {
            canonical_path,
            text,
        },
    })
}
fn resolved(root: &Path, m: &Manifest) -> Result<(Value, HashMap<String, PackageSource>), String> {
    let mut entries = Vec::new();
    let mut packages = HashMap::new();
    let mut paths = BTreeSet::new();
    let mut bytes = 0usize;
    for (n, d) in &m.dependencies {
        let r = resolve(root, n, d)?;
        if !paths.insert(r.package.canonical_path.clone()) {
            return Err("duplicate dependency file".into());
        }
        bytes += r.package.text.len();
        if bytes > 2_000_000 {
            return Err("dependency source limit exceeded".into());
        }
        entries.push(r.entry);
        packages.insert(n.clone(), r.package);
    }
    Ok((json!({"format":1,"packages":entries}), packages))
}
pub fn root_for(entry: &Path) -> Result<PathBuf, String> {
    fs::canonicalize(entry)
        .map_err(|e| e.to_string())?
        .parent()
        .map(Path::to_path_buf)
        .ok_or("entry has no project root".into())
}
pub fn locked(root: &Path, m: &Manifest) -> Result<HashMap<String, PackageSource>, String> {
    let lockpath = root.join("ternscript.lock");
    if m.dependencies.is_empty() {
        if fs::symlink_metadata(&lockpath).is_ok() {
            let text = read_file(&lockpath, 65536)?;
            let lock =
                tern_json_core::strict_value(text.as_bytes()).ok_or("invalid ternscript.lock")?;
            if lock != json!({"format":1,"packages":[]}) {
                return Err("stale lock: run ternscript pkg lock".into());
            }
        }
        return Ok(HashMap::new());
    }
    let (expected, packages) = resolved(root, m)?;
    let text = read_file(&lockpath, 65536)
        .map_err(|_| "missing or invalid ternscript.lock; run ternscript pkg lock".to_owned())?;
    let lock = tern_json_core::strict_value(text.as_bytes())
        .ok_or("invalid ternscript.lock; run ternscript pkg lock")?;
    if lock != expected {
        return Err(
            "dependency content/version or lock changed; review and run ternscript pkg lock".into(),
        );
    }
    Ok(packages)
}
fn lock_text(v: &Value) -> String {
    serde_json::to_string_pretty(v).unwrap() + "\n"
}
fn save_lock(root: &Path, v: &Value) -> Result<(), String> {
    let p = root.join("ternscript.lock");
    let old = match fs::symlink_metadata(&p) {
        Ok(_) => Some(read_file(&p, 65536)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.to_string()),
    };
    atomic_text(&p, old.as_deref(), &lock_text(v)).map_err(|e| e.to_string())
}
pub fn run(args: Vec<String>) -> Result<(), String> {
    let root = fs::canonicalize(".").map_err(|e| e.to_string())?;
    if args.first().is_some_and(|a| a == "pack") && args.len() == 1 {
        return pack(&root);
    }
    if args.first().is_some_and(|a| a == "install") && args.len() == 2 {
        return install(&root, Path::new(&args[1]));
    }
    #[cfg(not(windows))]
    if args.first().is_some_and(|a| a == "install-signed") {
        let text = crate::packages_signed::verify_args(&args[1..])?;
        println!("Verified publisher and exact package snapshot");
        return install_text(&root, &text);
    }
    let p = root.join("ternscript.toml");
    let old = read_file(&p, 65536)?;
    let m = Manifest::parse(&old).map_err(|e| e.to_string())?;
    match args.first().map(String::as_str) {
        Some("list") if args.len() == 1 => {
            let (_, packages) = resolved(&root, &m)?;
            for (n, d) in &m.dependencies {
                println!("{n} {} {}", d.version, d.path);
            }
            println!("{} local package(s)", packages.len());
            Ok(())
        }
        Some("lock") if args.len() == 1 => {
            let (v, _) = resolved(&root, &m)?;
            save_lock(&root, &v)?;
            println!("Locked {} local package(s)", m.dependencies.len());
            Ok(())
        }
        Some("add") if args.len() == 2 => {
            let path = &args[1];
            let dir = resolve_dir(&root, path)?;
            let other = Manifest::parse(&read_file(&dir.join("ternscript.toml"), 65536)?)
                .map_err(|e| e.to_string())?;
            let name = other
                .name
                .filter(|n| valid_name(n))
                .ok_or("package name must be ASCII identifier")?;
            let version = other
                .version
                .filter(|v| valid_version(v))
                .ok_or("package needs exact X.Y.Z version")?;
            if m.dependencies.contains_key(&name) {
                return Err(format!(
                    "{name} already present; remove it first or edit manifest then lock"
                ));
            }
            let mut doc = old
                .parse::<toml_edit::DocumentMut>()
                .map_err(|e| e.to_string())?;
            let mut inline = toml_edit::InlineTable::new();
            inline.insert("path", toml_edit::Value::from(path.as_str()));
            inline.insert("version", toml_edit::Value::from(version.as_str()));
            doc["dependencies"][&name] = toml_edit::value(inline);
            let new = doc.to_string();
            let check = Manifest::parse(&new).map_err(|e| e.to_string())?;
            let (v, _) = resolved(&root, &check)?;
            atomic_text(&p, Some(&old), &new).map_err(|e| e.to_string())?;
            save_lock(&root, &v)?;
            println!("Added {name} {version}");
            Ok(())
        }
        Some("remove") if args.len() == 2 => {
            let n = &args[1];
            if !m.dependencies.contains_key(n) {
                return Err(format!("package {n} not declared"));
            }
            let mut doc = old
                .parse::<toml_edit::DocumentMut>()
                .map_err(|e| e.to_string())?;
            doc["dependencies"]
                .as_table_like_mut()
                .ok_or("invalid dependencies table")?
                .remove(n);
            let new = doc.to_string();
            let check = Manifest::parse(&new).map_err(|e| e.to_string())?;
            let (v, _) = resolved(&root, &check)?;
            atomic_text(&p, Some(&old), &new).map_err(|e| e.to_string())?;
            save_lock(&root, &v)?;
            println!("Removed {n} (source directory retained)");
            Ok(())
        }
        _ => Err(
            "usage: ternscript pkg add <project-relative-dir> | remove <name> | list | lock | pack | install <archive>".into(),
        ),
    }
}

// Deterministic and portable, deliberately single-file archive. No tar extraction,
// paths inside archive, network, scripts, or implicit writes outside project.
fn bundle(manifest: &str, source: &str) -> Result<Value, String> {
    let m = Manifest::parse(manifest).map_err(|e| e.to_string())?;
    let has_grants = m.has_capability_grants();
    let name = m
        .name
        .filter(|n| valid_name(n))
        .ok_or("package name must be ASCII identifier")?;
    let version = m
        .version
        .filter(|v| valid_version(v))
        .ok_or("package needs exact numeric X.Y.Z version")?;
    if manifest.len() > 65536
        || source.len() > 1_000_000
        || !m.dependencies.is_empty()
        || has_grants
    {
        return Err(
            "package may not grant its own capabilities or depend on other packages".into(),
        );
    }
    let parsed = tern_compiler::syntax::parse(source).map_err(|e| e.to_string())?;
    if !parsed.entry.is_empty() || parsed.imports.iter().any(|i| !i.path.starts_with("std.")) {
        return Err("package archive must contain a single-file library".into());
    }
    Ok(
        json!({"format":1,"name":name,"version":version,"manifest":manifest,"source":source,"manifest_sha256":hash(manifest),"source_sha256":hash(source)}),
    )
}
fn create_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    f.write_all(bytes)
        .and_then(|()| f.sync_all())
        .map_err(|e| e.to_string())
}
fn pack(root: &Path) -> Result<(), String> {
    let manifest = read_file(&root.join("ternscript.toml"), 65536)?;
    let source = read_file(&root.join("main.tern"), 1_000_000)?;
    let v = bundle(&manifest, &source)?;
    let ast = tern_compiler::modules::load(&root.join("main.tern")).map_err(|e| e.to_string())?;
    tern_compiler::semantic::analyze(&ast).map_err(|e| format!("package check: {e}"))?;
    let name = v["name"].as_str().unwrap();
    let ver = v["version"].as_str().unwrap();
    let out = root.join(format!("{name}-{ver}.ternpkg"));
    let text = lock_text(&v);
    if fs::symlink_metadata(&out).is_ok() {
        if read_file(&out, 4_000_000)? != text {
            return Err("archive exists with different content; refusing overwrite".into());
        }
    } else {
        create_file(&out, text.as_bytes())?;
    }
    println!("Packed {} (SHA-256 {})", out.display(), hash(&text));
    Ok(())
}
fn install(root: &Path, archive: &Path) -> Result<(), String> {
    let text = read_file(archive, 4_000_000)?;
    install_text(root, &text)
}
fn install_text(root: &Path, text: &str) -> Result<(), String> {
    let old = read_file(&root.join("ternscript.toml"), 65536)?;
    let project = Manifest::parse(&old).map_err(|e| e.to_string())?;
    let v = tern_json_core::strict_value(text.as_bytes()).ok_or("invalid package archive")?;
    let manifest = v["manifest"]
        .as_str()
        .ok_or("archive must contain manifest")?;
    let source = v["source"].as_str().ok_or("archive must contain source")?;
    if bundle(manifest, source)? != v {
        return Err("archive metadata/hash validation failed".into());
    }
    let name = v["name"].as_str().unwrap();
    let version = v["version"].as_str().unwrap();
    if project.dependencies.contains_key(name) {
        return Err("package already declared; remove it before installing".into());
    }
    let container = root.join("packages");
    match fs::symlink_metadata(&container) {
        Ok(m) if m.is_dir() && !m.file_type().is_symlink() => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir(&container).map_err(|e| e.to_string())?
        }
        _ => return Err("packages location must be a regular project directory".into()),
    }
    let path = format!("packages/{name}-{version}");
    let dir = root.join(&path);
    fs::create_dir(&dir).map_err(|e| format!("install target must not exist: {e}"))?;
    // Content is validated before any writes; only our own two files are created.
    let result = (|| {
        create_file(&dir.join("ternscript.toml"), manifest.as_bytes())?;
        create_file(&dir.join("main.tern"), source.as_bytes())?;
        let ast =
            tern_compiler::modules::load(&dir.join("main.tern")).map_err(|e| e.to_string())?;
        tern_compiler::semantic::analyze(&ast).map_err(|e| e.to_string())?;
        run(vec!["add".into(), path])
    })();
    if result.is_err() {
        // Only clean up an unreferenced, unchanged archive extraction; fail closed
        // if the manifest has already changed or an external edit occurred.
        if fs::read_to_string(root.join("ternscript.toml"))
            .ok()
            .as_deref()
            == Some(&old)
        {
            for (file, expected) in [("ternscript.toml", manifest), ("main.tern", source)] {
                let file = dir.join(file);
                if read_file(&file, 1_000_000).ok().as_deref() == Some(expected) {
                    let _ = fs::remove_file(file);
                }
            }
            let _ = fs::remove_dir(&dir);
        }
    }
    result
}
