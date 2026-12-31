use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use tern_compiler::formatter;
fn gather(path: &Path, depth: usize, out: &mut Vec<PathBuf>) -> io::Result<()> {
    if depth > 16 || out.len() > 256 {
        return Err(io::Error::other("formatter project limit exceeded"));
    }
    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() {
        return Err(io::Error::other("symlink formatting refused"));
    }
    if meta.is_file() {
        if path.extension().is_some_and(|s| s == "tern") {
            out.push(path.to_path_buf());
        }
        return Ok(());
    }
    if !meta.is_dir() {
        return Err(io::Error::other("not regular file/directory"));
    }
    for e in fs::read_dir(path)? {
        let e = e?;
        let name = e.file_name();
        let name = name.to_string_lossy();
        let t = e.file_type()?;
        if name.starts_with('.')
            || ["target", "vendor", "node_modules", "dist"].contains(&name.as_ref())
            || t.is_symlink()
        {
            continue;
        }
        if t.is_dir() || (t.is_file() && e.path().extension().is_some_and(|s| s == "tern")) {
            gather(&e.path(), depth + 1, out)?;
        }
    }
    Ok(())
}
pub fn atomic_text(path: &Path, old: Option<&str>, new: &str) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let existing = match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() && !m.file_type().is_symlink() => Some(m),
        Ok(_) => return Err(io::Error::other("refusing nonregular output")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    if let Some(old) = old {
        if fs::read_to_string(path)? != old {
            return Err(io::Error::other("source changed while formatting"));
        }
    }
    let tmp = parent.join(format!(
        ".tern-tmp-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let mut out = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)?;
    let result = (|| {
        out.write_all(new.as_bytes())?;
        out.sync_all()?;
        if let Some(m) = existing {
            fs::set_permissions(&tmp, m.permissions())?;
        }
        drop(out);
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}
pub fn run(args: Vec<String>) -> Result<bool, String> {
    let (mut check, mut write, mut paths) = (false, false, Vec::new());
    for a in args {
        match a.as_str() {
            "--check" => check = true,
            "--write" => write = true,
            _ if a.starts_with('-') => return Err(format!("unknown fmt option {a}")),
            _ => paths.push(PathBuf::from(a)),
        }
    }
    if check && write {
        return Err("choose --check or --write".into());
    }
    if paths.is_empty() {
        paths.push(if check || write {
            ".".into()
        } else {
            "main.tern".into()
        });
    }
    let mut files = Vec::new();
    for p in paths {
        gather(&p, 0, &mut files).map_err(|e| e.to_string())?;
    }
    files.sort();
    files.dedup();
    if files.is_empty() || files.len() > 256 {
        return Err("expected 1..256 .tern files".into());
    }
    if !check && !write && files.len() != 1 {
        return Err("multi-file fmt requires --check or --write".into());
    }
    let mut changed = 0;
    // Validate every candidate first, so malformed source is never partially formatted.
    let mut pending = Vec::new();
    for path in files {
        if fs::metadata(&path).map_err(|e| e.to_string())?.len() > 1_000_000 {
            return Err("source exceeds 1 MB".into());
        }
        let old = fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let new = formatter::format(&old).map_err(|e| format!("{}:{e}", path.display()))?;
        if old != new {
            changed += 1;
            if check {
                eprintln!("Would format {}", path.display());
            }
        }
        pending.push((path, old, new));
    }
    for (path, old, new) in pending {
        if write && old != new {
            atomic_text(&path, Some(&old), &new).map_err(|e| e.to_string())?;
            println!("Formatted {}", path.display());
        } else if !check && !write {
            print!("{new}");
        }
    }
    Ok(!check || changed == 0)
}
