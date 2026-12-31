//! Shared portable full-stack source template, never executes code while scaffolding.
use std::{
    io,
    path::Path,
    process::{Command, Stdio},
};
const NOTES_SERVER: &str = include_str!("../../../examples/persistent_notes/server.tern");
const NOTES_UI: &str = include_str!("../../../examples/persistent_notes/ui/main.tern");
const NOTES_HTML: &[u8] = include_bytes!("../../../examples/persistent_notes/ui/index.html");
const NOTES_JS: &[u8] = include_bytes!("../../../examples/persistent_notes/ui/app.mjs");
const NOTES_CSS: &[u8] = include_bytes!("../../../examples/persistent_notes/ui/style.css");
const NOTES_UI_MANIFEST: &[u8] =
    include_bytes!("../../../examples/persistent_notes/ui/ternscript.toml");

pub const DEV_CONFIG: &str = "tern-dev.json";
pub const DEV_STORE: &str = ".tern-dev-store";
pub fn project_name(name: &str) -> String {
    let candidate = name.replace('-', "_");
    if crate::manifest::valid_name(&candidate) {
        candidate
    } else {
        "app".into()
    }
}
pub fn files(name: &str, port: u16) -> Vec<(&'static str, Vec<u8>)> {
    let name = project_name(name);
    let source = NOTES_SERVER.replace(
        "http.serve_routes(8097,",
        &format!("http.serve_routes({port},"),
    );
    let manifest = format!("[project]\nname = \"{name}\"\nversion = \"0.1.0\"\n\n[permissions]\ndatabase_store = \"notes\"\nnetwork_listen = [\"127.0.0.1:{port}\"]\n");
    let dev_port = if port == 8098 { 8099 } else { 8098 };
    let readme = format!(
        r#"# {name} — TernScript full-stack starter

Generated locally by TernScript. Backend is native TernScript (HTTP + TernDB).
Frontend application is compiled TernScript WebAssembly with a small JS bootstrap.
This is a local development starter, not a public deployment or production certification.

## Run locally (Linux x86-64 or native Windows x64)

Requires the TernScript compiler and its native runtime libraries, LLVM/linker
and Node for the local development supervisor. Install/activate them once. Windows also needs a supported Wasm-capable toolchain. Run **inside the project**.

```sh
ternscript dev .
```

This explicitly opts into the generated `tern-dev.json` settings: one loopback
listener and an owner-private local notes store. The CLI creates `.tern-dev-store`
on the first run; it never silently grants external access. Advanced/manual
Linux launch remains available:

```sh
# First run only: create a private data directory
mkdir -m 700 store
# Every launch: explicitly grant local listener and the named private store
TERN_ALLOW_LISTEN=127.0.0.1:{port} TERN_ALLOW_DB_STORE=notes TERN_DB_STORE_DIR="$(realpath store)" ternscript dev . --port {dev_port}
```

Open http://127.0.0.1:{dev_port} in your browser. Enter a note, click Save,
then Load. Saved text survives a clean restart.
Press Ctrl+C to stop the local dev supervisor. Reuse the same private store
on the next run rather than creating another directory.

- `server.tern`: typed backend routes, bounded SQLite migration, prepared parameters.
- `ui/main.tern`: actual TernUI, owned Text input, typed API callbacks.
- `ui/contracts.json`: generated directly from the backend compiler metadata.
- `ui/index.html`, `ui/style.css`, `ui/app.mjs`: authored assets and thin Wasm bootstrap.
- Manifests declare explicit permissions. Direct native runs still require operator grants; only the fixed local starter dev scope uses the generated configuration.
- The development supervisor serves only bounded known assets and typed
  same-origin routes; no secrets or source files are served.

After editing backend API declarations, regenerate and check:
```sh
ternscript contracts server.tern > ui/contracts.json
ternscript check server.tern
ternscript check ui/main.tern --target wasm
```

The native backend port is {port}. Select a different backend port at
scaffolding using `--backend-port PORT`; the dev port must differ.
The dev session remains active until stopped (Ctrl+C). Use --bounded to
retain the example's 100-connection and idle limits for a finite test run.
Do not expose either loopback port publicly. Protect the private store and
do not commit it. No database or listening socket is created by scaffolding.
"#
    );

    vec![
        ("server.tern", source.into_bytes()),
        ("ternscript.toml", manifest.into_bytes()),
        ("ui/main.tern", NOTES_UI.as_bytes().to_vec()),
        ("ui/ternscript.toml", NOTES_UI_MANIFEST.to_vec()),
        ("ui/index.html", NOTES_HTML.to_vec()),
        ("ui/app.mjs", NOTES_JS.to_vec()),
        ("ui/style.css", NOTES_CSS.to_vec()),
        ("README.md", readme.into_bytes()),
        (
            ".gitignore",
            b"/store/\n/.tern-dev-store/\n/.tern-build/\n/ui/.tern-build/\n".to_vec(),
        ),
        (
            DEV_CONFIG,
            format!("{{\"schema\":1,\"backend_port\":{port},\"store\":\"notes\"}}\n").into_bytes(),
        ),
    ]
}
pub fn contracts(server: &Path, port: u16) -> io::Result<Vec<u8>> {
    let exe = std::env::current_exe()?;
    let result = Command::new(exe)
        .arg("contracts")
        .arg(server)
        .stdin(Stdio::null())
        .output()?;
    // Compiler input is fixed template source, not an existing project.
    // A failed export leaves an inspectable partial scaffold; no deletion.
    if !result.status.success() || result.stdout.is_empty() || result.stdout.len() > 65536 {
        return Err(io::Error::other("template contract generation failed"));
    }
    let value = tern_json_core::strict_value(&result.stdout)
        .ok_or_else(|| io::Error::other("template generated invalid contract"))?;
    let eps = value["endpoints"]
        .as_array()
        .filter(|x| x.len() == 3)
        .ok_or_else(|| io::Error::other("template contract endpoint count changed"))?;
    for (ep, expected) in eps.iter().zip([
        ("POST", "/notes/{id}"),
        ("GET", "/notes/{id}"),
        ("GET", "/version/{id}"),
    ]) {
        if ep["port"].as_u64() != Some(u64::from(port))
            || ep["method"].as_str() != Some(expected.0)
            || ep["path"].as_str() != Some(expected.1)
        {
            return Err(io::Error::other("template typed contract mismatch"));
        }
    }
    Ok(result.stdout)
}
