//! Minimal native Windows launcher. Only a trusted user-local setup writes
//! this configuration; no shells, PATH search, or per-project installation.
use std::{
    collections::BTreeMap,
    env, fs, io,
    path::{Path, PathBuf},
    process::{self, Command},
};

fn file(path: &Path) -> io::Result<()> {
    let info = fs::symlink_metadata(path)?;
    if !path.is_absolute() || !info.is_file() || info.file_type().is_symlink() {
        return Err(io::Error::other("invalid configured executable"));
    }
    Ok(())
}
fn run() -> io::Result<i32> {
    let exe = env::current_exe()?;
    let dir = exe
        .parent()
        .ok_or_else(|| io::Error::other("launcher directory missing"))?;
    let config = dir.join("ternscript.config");
    file(&config)?;
    if config.metadata()?.len() > 32768 {
        return Err(io::Error::other("invalid configuration size"));
    }
    let mut entries = BTreeMap::new();
    let data = fs::read_to_string(&config)?;
    for line in data.lines() {
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| io::Error::other("invalid configuration"))?;
        if ![
            "cli",
            "TERN_CLANG",
            "TERN_WASM_CLANG",
            "TERN_WASM_LD",
            "TERN_NODE",
        ]
        .contains(&key)
            || entries.insert(key, PathBuf::from(value)).is_some()
        {
            return Err(io::Error::other("invalid configuration field"));
        }
    }
    let cli = entries
        .remove("cli")
        .ok_or_else(|| io::Error::other("compiler missing"))?;
    if entries.len() != 4 {
        return Err(io::Error::other("setup incomplete"));
    }
    file(&cli)?;
    if fs::canonicalize(&cli)? == fs::canonicalize(&exe)? {
        return Err(io::Error::other("launcher recursion denied"));
    }
    let mut child = Command::new(cli);
    for (key, path) in entries {
        file(&path)?;
        child.env(key, path);
    }
    child.args(env::args_os().skip(1));
    Ok(child.status()?.code().unwrap_or(1))
}
fn main() {
    match run() {
        Ok(code) => process::exit(code),
        Err(e) => {
            eprintln!("TernScript setup incomplete: {e}. Run TernScript Setup again.");
            process::exit(1);
        }
    }
}
