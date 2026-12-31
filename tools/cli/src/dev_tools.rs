//! Local developer tooling. No implicit network activity or environment grants.
use crate::manifest::{valid_name, Manifest};
use serde_json::{json, Value};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
use tern_compiler::{
    contracts,
    effects::Report,
    semantic::Analysis,
    syntax::{Program, Ty},
};

/// Refuse existing source or manifest (including symlinks). create_new is the
/// authoritative no-overwrite check; preflight avoids normal partial scaffolds.
pub fn scaffold(dir: &Path) -> io::Result<()> {
    let metadata = fs::symlink_metadata(dir)?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err(io::Error::other(
            "project must be an existing directory, not a symlink",
        ));
    }
    let root = fs::canonicalize(dir)?;
    let name = root
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| valid_name(n))
        .unwrap_or("app");
    let source = root.join("main.tern");
    let manifest = root.join("ternscript.toml");
    for p in [&source, &manifest] {
        match fs::symlink_metadata(p) {
            Ok(_) => {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "init refuses to replace main.tern or ternscript.toml",
                ))
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    let manifest_text = crate::scaffold_core::basic_manifest(name);
    // Neither destination is ever truncated. A rare I/O/concurrent-writer
    // failure can leave a partial scaffold; don't delete an unknown file.
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(source)?
        .write_all(crate::scaffold_core::BASIC_SOURCE.as_bytes())?;
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(manifest)?
        .write_all(manifest_text.as_bytes())?;
    Ok(())
}

fn new_usage() -> io::Error {
    io::Error::other("usage: ternscript new DIR [--template basic|fullstack] [--backend-port PORT]")
}

pub fn new_project(mut args: impl Iterator<Item = String>) -> io::Result<PathBuf> {
    let mut path = None;
    let mut template = None;
    let mut backend_port = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--template" if template.is_none() => {
                let t = args.next().ok_or_else(new_usage)?;
                if !matches!(t.as_str(), "basic" | "fullstack") {
                    return Err(new_usage());
                }
                template = Some(t);
            }
            "--backend-port" if backend_port.is_none() => {
                let p = args.next().ok_or_else(new_usage)?;
                let n = p
                    .parse::<u16>()
                    .ok()
                    .filter(|n| *n >= 1024 && n.to_string() == p)
                    .ok_or_else(|| {
                        io::Error::other("backend port must be canonical 1024..65535")
                    })?;
                backend_port = Some(n);
            }
            _ if !arg.starts_with('-') && path.is_none() && !arg.is_empty() => {
                path = Some(PathBuf::from(arg));
            }
            _ => return Err(new_usage()),
        }
    }
    let path = path.ok_or_else(new_usage)?;
    if template.as_deref() != Some("fullstack") {
        if backend_port.is_some() {
            return Err(io::Error::other(
                "--backend-port requires --template fullstack",
            ));
        }
        fs::create_dir(&path)?;
        scaffold(&path)?;
    } else {
        fullstack_scaffold(&path, backend_port.unwrap_or(8097))?;
    }
    Ok(path)
}

fn private_dir(path: &Path) -> io::Result<()> {
    // Fixed new directories, never adopting a pre-existing directory or link.
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new().mode(0o700).create(path)
}
fn write_new(path: &Path, contents: &[u8]) -> io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(contents)
}

/// The template is bundled source only; generate typed contracts with the
/// same compiler, never run the app or automatically grant runtime access.
fn fullstack_scaffold(path: &Path, port: u16) -> io::Result<()> {
    private_dir(path)?;
    let root = fs::canonicalize(path)?;
    let name = root.file_name().and_then(|n| n.to_str()).unwrap_or("app");
    let ui = root.join("ui");
    private_dir(&ui)?;
    for (filename, data) in crate::fullstack::files(name, port) {
        write_new(&root.join(filename), &data)?;
    }
    let output = crate::fullstack::contracts(&root.join("server.tern"), port)?;
    write_new(&ui.join("contracts.json"), &output)?;
    Ok(())
}

fn type_name(p: &Program, t: Ty) -> String {
    match t {
        Ty::Record(id) | Ty::OwnerRecord(id) => p
            .records
            .iter()
            .find(|r| r.id == id)
            .map(|r| r.name.clone())
            .unwrap_or_else(|| t.name()),
        Ty::Array(item, n) => format!("Array<{},{}>", type_name(p, item.ty()), n),
        Ty::Option(item) => format!("Option<{}>", type_name(p, item.ty())),
        Ty::Result(a, b) => format!("Result<{},{}>", type_name(p, a.ty()), type_name(p, b.ty())),
        _ => t.name(),
    }
}
fn effects_value(r: &Report) -> Value {
    serde_json::from_str(&r.json()).expect("compiler-generated effect metadata")
}
fn contract_value(p: &Program, a: &Analysis) -> Value {
    serde_json::from_str(&contracts::json(&a.contracts, &p.records))
        .expect("compiler-generated contract metadata")
}
pub fn documentation(
    p: &Program,
    a: &Analysis,
    r: &Report,
    m: &Manifest,
    wasm: bool,
    machine: bool,
) {
    let effects = effects_value(r);
    let contract = contract_value(p, a);
    let functions=p.functions.iter().map(|f| {
        let sig=&a.funcs[&f.name];
        let params=f.params.iter().zip(&sig.args).map(|((name,_), ty)|json!({"name":name,"type":type_name(p,*ty)})).collect::<Vec<_>>();
        let effect=effects["functions"].as_array().and_then(|fs|fs.iter().find(|x|x["name"]==f.name)).map(|x|x["effects"].clone()).unwrap_or_else(||json!([]));
        json!({"name":f.name,"public":f.public,"async":f.asynchronous,"parameters":params,"return":type_name(p,sig.ret),"effects":effect})
    }).collect::<Vec<_>>();
    let records=p.records.iter().map(|record| json!({
        "name":record.name,
        "fields":record.fields.iter().map(|(name,ty)|json!({"name":name,"type":type_name(p,*ty)})).collect::<Vec<_>>()
    })).collect::<Vec<_>>();
    // Metadata only; no AST bodies, source literals, SQL statements, token
    // contents or file input data. Names are compiler-resolved identifiers.
    let report = json!({
        "schema":1,"kind":"documentation","target":if wasm {"wasm"}else{"native-linux-x86_64"},
        "project":{"name":m.name.as_deref().filter(|n|valid_name(n)).unwrap_or("app"),"version":m.version.as_deref().filter(|v|crate::manifest::valid_version(v))},
        "functions":functions,"records":records,"effects":effects,"contracts":contract
    });
    if machine {
        println!("{}", serde_json::to_string_pretty(&report).unwrap());
        return;
    }
    println!("# TernScript project documentation\n\nProject: `{}`\n\nTarget: `{}`\n\nGenerated from resolved types and contracts; no application code was executed.",report["project"]["name"].as_str().unwrap(),report["target"].as_str().unwrap());
    println!("\n## Records\n");
    for record in records {
        println!("```tern\nstruct {} {{", record["name"].as_str().unwrap());
        for field in record["fields"].as_array().unwrap() {
            println!(
                "    {}: {}",
                field["name"].as_str().unwrap(),
                field["type"].as_str().unwrap()
            );
        }
        println!("}}\n```");
    }
    println!("\n## Functions\n");
    for f in functions {
        let params = f["parameters"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| {
                format!(
                    "{}: {}",
                    v["name"].as_str().unwrap(),
                    v["type"].as_str().unwrap()
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        println!(
            "- `{}{}fn {}({params}) -> {}`",
            if f["public"].as_bool() == Some(true) {
                "pub "
            } else {
                ""
            },
            if f["async"].as_bool() == Some(true) {
                "async "
            } else {
                ""
            },
            f["name"].as_str().unwrap(),
            f["return"].as_str().unwrap()
        );
        let bits = f["effects"].as_array().unwrap();
        if !bits.is_empty() {
            println!(
                "  - Effects: {}",
                bits.iter()
                    .map(|x| x.as_str().unwrap())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
    }
    println!("\n## Required capabilities\n");
    let needs = effects["required"].as_array().unwrap();
    if needs.is_empty() {
        println!("None.");
    } else {
        for n in needs {
            println!("- `{}`", n.as_str().unwrap());
        }
    }
    println!(
        "\n## Generated HTTP contracts\n\n```json\n{}\n```",
        serde_json::to_string_pretty(&contract).unwrap()
    );
}

pub fn audit(
    m: &Manifest,
    r: &Report,
    package_count: usize,
    manifest_present: bool,
    lock_present: bool,
    wasm: bool,
    machine: bool,
) {
    let report = json!({
        "schema":1,"kind":"local_integrity_audit","status":"pass",
        "scope":"local package lock SHA-256 snapshot integrity, manifest capability validation, typed source analysis and frontend contract binding",
        "target":if wasm {"wasm"}else{"native-linux-x86_64"},
        "manifest":if manifest_present {"validated"}else{"absent_default_denial"},
        "dependency_lock":if lock_present {"verified"}else{"not_required"},
        "verified_dependency_count":package_count,
        "dependencies":m.dependencies.iter().map(|(name,d)|json!({"name":name,"version":d.version})).collect::<Vec<_>>(),
        "required_effects":effects_value(r)["required"],
        "application_executed":false,
        "network_used":false,
        "vulnerability_scan":false,
        "independent_security_audit":false,
        "production_certification":false
    });
    if machine {
        println!("{}", serde_json::to_string_pretty(&report).unwrap());
    } else {
        println!("Local integrity audit: PASS");
        println!(
            "Manifest: {}\nDependency lock: {}\nVerified local packages: {package_count}",
            report["manifest"].as_str().unwrap(),
            report["dependency_lock"].as_str().unwrap()
        );
        println!(
            "Required effects: {}",
            report["required_effects"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_str().unwrap())
                .collect::<Vec<_>>()
                .join(", ")
        );
        println!("No application execution or network access. Not a vulnerability scan, independent security audit, or production certification.");
    }
}
pub fn bounded_count(raw: &str, min: usize, max: usize) -> Option<usize> {
    if raw.is_empty()
        || (raw.len() > 1 && raw.starts_with('0'))
        || !raw.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    raw.parse::<usize>()
        .ok()
        .filter(|n| (min..=max).contains(n))
}

/// Actual out-of-process wall-clock benchmark, with explicit effect policy in
/// compiler dispatch. Output pipes are never retained; no process input/env.
pub fn benchmark(
    bin: &Path,
    runs: usize,
    warmups: usize,
    codegen_link: Duration,
    machine: bool,
) -> Result<(), String> {
    let total_start = Instant::now();
    let total_deadline = total_start + Duration::from_secs(60);
    let mut samples = Vec::with_capacity(runs);
    for i in 0..(runs + warmups) {
        let start = Instant::now();
        if start >= total_deadline {
            return Err("benchmark total deadline exceeded".into());
        }
        let deadline = (start + Duration::from_secs(10)).min(total_deadline);
        let mut child = Command::new(bin)
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => {}
                Err(e) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("benchmark wait failed: {e}"));
                }
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                return Err("benchmark child timed out (10s per run / 60s total)".into());
            }
            std::thread::sleep(Duration::from_micros(200));
        };
        if !status.success() {
            return Err(format!("benchmark child failed: {status}"));
        }
        if i >= warmups {
            samples.push(start.elapsed().as_secs_f64() * 1000.0)
        }
    }
    samples.sort_by(f64::total_cmp);
    let quantile = |p: f64| samples[((runs - 1) as f64 * p).floor() as usize];
    let mean = samples.iter().sum::<f64>() / runs as f64;
    let description="native process launch + execution + bounded polling wall-clock milliseconds; codegen/link measured separately; stdout/stderr discarded; no comparative or production claim";
    let report = json!({"schema":1,"kind":"native_process_benchmark","scope":description,"runs":runs,"warmups":warmups,"executable_bytes":fs::metadata(bin).map_err(|e|e.to_string())?.len(),"codegen_link_ms":codegen_link.as_secs_f64()*1000.0,"elapsed_ms":total_start.elapsed().as_secs_f64()*1000.0,"min_ms":samples[0],"p50_ms":quantile(0.5),"p95_ms":quantile(0.95),"max_ms":samples[runs-1],"mean_ms":mean,"samples_ms":samples});
    if machine {
        println!("{}", serde_json::to_string_pretty(&report).unwrap())
    } else {
        println!("Native benchmark: {runs} runs ({warmups} warmups)");
        println!("Executable: {} bytes", report["executable_bytes"]);
        println!(
            "min {:.3} ms, p50 {:.3} ms, p95 {:.3} ms, max {:.3} ms, mean {:.3} ms",
            samples[0],
            quantile(0.5),
            quantile(0.95),
            samples[runs - 1],
            mean
        );
        println!("{description}");
    }
    Ok(())
}
