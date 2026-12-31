//! Local export of a bounded, authenticated deployment bundle. No account
//! access, network publication or credential material is performed by the CLI.
use crate::{manifest::Manifest, Temp};
use serde_json::{json, Value};
use std::{
    env, fs, io,
    io::Read,
    path::{Path, PathBuf},
    process::Command,
};
const GATEWAY: &str = include_str!("deploy_gateway.mjs");
const HOST: &str = include_str!("../../../targets/wasm/tern-host.mjs");
fn err(s: &str) -> io::Error {
    io::Error::other(s)
}
fn regular(p: &Path, max: u64) -> io::Result<Vec<u8>> {
    let m = fs::symlink_metadata(p)?;
    if !m.is_file() || m.len() > max || fs::canonicalize(p)? != p {
        return Err(err("invalid deployment input"));
    }
    let mut o = fs::OpenOptions::new();
    o.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let f = o.open(p)?;
    if !f.metadata()?.is_file() {
        return Err(err("invalid input"));
    }
    let mut b = Vec::new();
    f.take(max + 1).read_to_end(&mut b)?;
    if b.len() as u64 > max {
        return Err(err("oversized input"));
    }
    Ok(b)
}
pub fn run(mut args: impl Iterator<Item = String>) -> io::Result<PathBuf> {
    let (mut project, mut target, mut out) = (None, None, None);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--target" if target.is_none() => {
                target = Some(args.next().ok_or_else(|| err("missing target"))?)
            }
            "-o" | "--output" if out.is_none() => {
                out = Some(PathBuf::from(
                    args.next().ok_or_else(|| err("missing output"))?,
                ))
            }
            _ if !a.starts_with('-') && project.is_none() => project = Some(PathBuf::from(a)),
            _ => return Err(err(
                "usage: ternscript deploy [PROJECT] --target vercel|railway|docker [-o NEW_DIR]",
            )),
        }
    }
    let target = target.unwrap_or_else(|| "vercel".into());
    if !matches!(target.as_str(), "vercel" | "railway" | "docker") {
        return Err(err("unsupported deployment target"));
    }
    if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        return Err(err("deployment export currently requires Linux x86-64"));
    }
    let root = fs::canonicalize(project.unwrap_or_else(|| PathBuf::from(".")))?;
    let backend = root.join("server.tern");
    regular(&backend, 2 * 1024 * 1024)?;
    regular(&root.join("ternscript.toml"), 65536)?;
    let manifest = Manifest::load(&backend).map_err(|e| err(&e.to_string()))?;
    if !manifest.bearer
        || manifest.tls
        || manifest.users
        || manifest.hydration
        || manifest.ports.len() != 1
        || manifest.db
        || manifest.pg.is_some()
        || manifest.redis.is_some()
        || manifest.maria.is_some()
        || manifest.mongo.is_some()
        || manifest.firestore.is_some()
        || manifest.firestore_cloud_write
        || manifest.firestore_cloud_delete
        || (manifest.firestore_cloud.is_some() && !manifest.firestore_cloud_http_read)
        || !manifest.read_files.is_empty()
        || manifest.process_args
        || manifest.stdin_read
    {
        return Err(err("deployment preview requires one bearer-protected HTTP port; only no database, SQLite private volume, or Firestore cloud is supported"));
    }
    if target == "vercel" && manifest.store.is_some() {
        return Err(err("Vercel has no persistent local database; select external Firestore cloud or a stateless app"));
    }
    let port = *manifest.ports.iter().next().unwrap();
    if port == 8080 {
        return Err(err(
            "backend port 8080 conflicts with default platform port",
        ));
    }
    let exe = env::current_exe()?;
    let contract = Command::new(&exe).arg("contracts").arg(&backend).output()?;
    if !contract.status.success() || contract.stdout.len() > 65536 {
        return Err(err("cannot export backend contract"));
    }
    let v: Value = serde_json::from_slice(&contract.stdout).map_err(|_| err("invalid contract"))?;
    let es = v["endpoints"]
        .as_array()
        .filter(|e| !e.is_empty() && e.len() <= 16)
        .ok_or_else(|| err("expected 1..16 routes"))?;
    if v["schemaVersion"] != 1 {
        return Err(err("unsupported contract schema"));
    }
    let mut routes = Vec::new();
    for e in es {
        let method = e["method"]
            .as_str()
            .filter(|m| matches!(*m, "GET" | "POST"))
            .ok_or_else(|| err("unsupported method"))?;
        let prefix = e["path"]
            .as_str()
            .and_then(|p| p.strip_suffix("/{id}"))
            .filter(|p| {
                p.starts_with('/')
                    && p.len() <= 128
                    && p.split('/').skip(1).all(|s| {
                        !s.is_empty()
                            && s.bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                    })
            })
            .ok_or_else(|| err("unsupported route"))?;
        if e["port"] != port
            || e["authentication"] != "bearer"
            || e.get("transport").is_some()
            || e.get("hydration").is_some()
            || e.get("contentType")
                .is_some_and(|c| c != "application/json")
        {
            return Err(err(
                "every route must be bearer-authenticated typed JSON on the single port",
            ));
        }
        let route = json!({"method":method,"prefix":prefix});
        if routes.contains(&route) {
            return Err(err("duplicate route"));
        }
        routes.push(route);
    }
    let dest = out.unwrap_or_else(|| PathBuf::from(format!("deploy-{target}")));
    let parent = fs::canonicalize(
        dest.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new(".")),
    )?;
    let dest = parent.join(dest.file_name().ok_or_else(|| err("invalid destination"))?);
    if fs::symlink_metadata(&dest).is_ok() {
        return Err(err("deployment export will not overwrite"));
    }
    let tmp = Temp::new()?;
    let bin = tmp.0.join("app-native");
    if !Command::new(&exe)
        .arg("build")
        .arg(&backend)
        .args(["--profile", "size", "-o"])
        .arg(&bin)
        .status()?
        .success()
    {
        return Err(err("native backend build failed"));
    }
    let ui = root.join("ui");
    let assets = tmp.0.join("public");
    fs::create_dir(&assets)?;
    if fs::symlink_metadata(&ui).is_ok() {
        if fs::canonicalize(&ui)? != ui || !ui.is_dir() {
            return Err(err("invalid UI root"));
        }
        let source = ui.join("main.tern");
        regular(&source, 2 * 1024 * 1024)?;
        regular(&ui.join("ternscript.toml"), 65536)?;
        for name in ["index.html", "app.mjs", "style.css"] {
            let p = ui.join(name);
            if name == "style.css" && !p.exists() {
                continue;
            }
            fs::write(assets.join(name), regular(&p, 2 * 1024 * 1024)?)?;
        }
        if !Command::new(&exe)
            .arg("build")
            .arg(&source)
            .args(["--target", "wasm", "--profile", "size", "-o"])
            .arg(assets.join("app.wasm"))
            .status()?
            .success()
        {
            return Err(err("Wasm build failed"));
        }
        fs::write(assets.join("tern-host.mjs"), HOST)?;
    }
    fs::write(assets.join("contracts.json"), &contract.stdout)?;
    let firestore=manifest.firestore_cloud.as_ref().map(|name|json!({"project":name,"auth":manifest.firestore_cloud_auth,"write":manifest.firestore_cloud_write,"delete":manifest.firestore_cloud_delete}));
    let cfg = json!({"target":target,"port":port,"routes":routes,"store":manifest.store,"firestore":firestore});
    fs::create_dir(&dest)?;
    // Output was nonexistent and created by us; no secret or original files copied.
    fs::copy(bin, dest.join("app-native"))?;
    fs::create_dir(dest.join("public"))?;
    for e in fs::read_dir(assets)? {
        let e = e?;
        fs::copy(e.path(), dest.join("public").join(e.file_name()))?;
    }
    fs::write(
        dest.join("deployment.json"),
        serde_json::to_vec_pretty(&cfg)?,
    )?;
    fs::write(dest.join("gateway.mjs"), GATEWAY)?;
    fs::write(dest.join("Dockerfile"),format!("FROM debian:trixie-slim\nRUN apt-get update && apt-get install -y --no-install-recommends nodejs ca-certificates libcurl4t64 && rm -rf /var/lib/apt/lists/* && useradd -u 10001 -m tern\nWORKDIR /app\nCOPY --chown=tern:tern app-native gateway.mjs deployment.json ./\nCOPY --chown=tern:tern public ./public\nRUN chmod 0555 app-native\nUSER tern\nENV PORT={} TERN_DEPLOY_BIND=0.0.0.0\nEXPOSE {}\nCMD [\"node\",\"gateway.mjs\"]\n",if target=="vercel"{80}else{8080},if target=="vercel"{80}else{8080}))?;
    fs::write(
        dest.join(".dockerignore"),
        "*\n!Dockerfile\n!app-native\n!gateway.mjs\n!deployment.json\n!public/\n!public/**\n",
    )?;
    fs::write(
        dest.join(".gitignore"),
        ".env\n.env.*\n*.key\n*.pem\n.tern-*\nnode_modules/\n.vercel/\n",
    )?;
    if target == "vercel" {
        fs::write(
            dest.join(".vercelignore"),
            ".env\n.env.*\n*.key\n*.pem\n.vercel/\n.git/\nnode_modules/\n",
        )?;
        fs::write(dest.join("vercel.json"), "{\"framework\":\"container\"}\n")?;
    }
    if target == "railway" {
        fs::write(dest.join("railway.json"),"{\"build\":{\"builder\":\"DOCKERFILE\"},\"deploy\":{\"healthcheckPath\":\"/healthz\",\"restartPolicyType\":\"ON_FAILURE\"}}\n")?;
    }
    fs::write(dest.join("DEPLOY.md"),"TernScript deployment preview (Linux x86-64). Set TERN_DEPLOY_BEARER to 64 random lowercase hexadecimal characters as a platform secret, and TERN_DEPLOY_TLS_TERMINATED=1 only behind trusted HTTPS termination. Do not commit secrets. Set PORT to port provided by hosting; local defaults 80 for Vercel and 8080 otherwise. Vercel: import this generated directory/repository with Container preset (beta). Railway: use Dockerfile. Docker: build locally; publish port to loopback for testing. SQLite on Docker/Railway requires a persistent owner-only mode 0700 volume and TERN_DEPLOY_STORE_DIR set to its absolute path. Firestore cloud requires TERN_DEPLOY_FIRESTORE_TOKEN runtime token; external project and refresh/expiry management are operator responsibilities. No public user sessions, automatic cloud publication, or production certification. For local execution: set PORT above 1024, TERN_DEPLOY_BEARER and run node gateway.mjs; loopback is default. API paths are /api + exported contract paths. Browser UI must request bearer explicitly; never embed it.\n")?;
    Ok(dest)
}
