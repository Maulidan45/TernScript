//! Native Windows setup executable. The package, installer, and launcher are
//! fixed build-time inputs; external dependencies are pinned in the embedded
//! setup script. Installs only for the current user.
use std::{
    env, fs,
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    process::{self, Command},
    time::{SystemTime, UNIX_EPOCH},
};

const PRODUCT: &[u8] = include_bytes!(env!("TERN_SETUP_PRODUCT"));
const PRODUCT_SHA: &str = env!("TERN_SETUP_PRODUCT_SHA");
const LAUNCHER: &[u8] = include_bytes!(env!("TERN_SETUP_LAUNCHER"));
const EDITOR_VSIX: &[u8] = include_bytes!(env!("TERN_SETUP_EDITOR_VSIX"));
const EDITOR_SHA: &str = env!("TERN_SETUP_EDITOR_SHA");
const EDITOR_SETUP: &str = include_str!("../../scripts/install-editors-windows.ps1");
const INSTALLER: &str = include_str!("../../scripts/install-windows.ps1");
const SETUP: &str = include_str!("../../scripts/setup-windows.ps1");

fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}
fn run(reuse: bool, editors: bool) -> io::Result<()> {
    let local =
        env::var_os("LOCALAPPDATA").ok_or_else(|| io::Error::other("LOCALAPPDATA missing"))?;
    let root = std::path::PathBuf::from(local);
    if !root.is_absolute() || !root.is_dir() {
        return Err(io::Error::other("invalid LocalAppData directory"));
    }
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    let stage = root.join(format!("TernScript-setup-{}-{stamp}", process::id()));
    fs::create_dir(&stage)?;
    let outcome = (|| {
        write_new(&stage.join("TernScript.zip"), PRODUCT)?;
        write_new(&stage.join("product.sha256"), PRODUCT_SHA.as_bytes())?;
        write_new(&stage.join("launcher.exe"), LAUNCHER)?;
        write_new(&stage.join("install-windows.ps1"), INSTALLER.as_bytes())?;
        let system =
            env::var_os("SystemRoot").ok_or_else(|| io::Error::other("SystemRoot missing"))?;
        let native = PathBuf::from(system)
            .join("System32")
            .join("WindowsPowerShell")
            .join("v1.0")
            .join("powershell.exe");
        let mut candidates = vec![native];
        if let Some(program_files) = env::var_os("ProgramFiles") {
            candidates.push(
                PathBuf::from(program_files)
                    .join("PowerShell")
                    .join("7")
                    .join("pwsh.exe"),
            );
        }
        // Launch the selected shell with *its own* built-in module directory.
        // PowerShell 7 can otherwise pass its incompatible PSModulePath into
        // Windows PowerShell 5.1. Don't load arbitrary user-supplied modules.
        let shell = candidates.into_iter().find_map(|ps| {
            if !ps.is_absolute() || !ps.is_file() {
                return None;
            }
            let modules = ps.parent()?.join("Modules");
            if !modules.is_dir() {
                return None;
            }
            let check = Command::new(&ps)
                .env("PSModulePath", &modules)
                .env("PSModuleAnalysisCachePath", stage.join("ModuleAnalysisCache"))
                .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command",
                       "$ErrorActionPreference='Stop'; Import-Module Microsoft.PowerShell.Security -ErrorAction Stop; Get-Command Get-Acl -ErrorAction Stop | Out-Null"])
                .output().ok()?;
            if check.status.success() {
                Some((ps, modules))
            } else {
                eprintln!("Built-in PowerShell module preflight did not pass; checking another installed shell if available.");
                None
            }
        }).ok_or_else(|| io::Error::other("No installed native PowerShell could load its built-in security module"))?;
        println!("Using verified built-in PowerShell modules.");
        let status = Command::new(&shell.0)
            .env("PSModulePath", &shell.1)
            .env(
                "PSModuleAnalysisCachePath",
                stage.join("ModuleAnalysisCache"),
            )
            .args([
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                SETUP,
            ])
            .env("TERN_SETUP_STAGE", &stage)
            .env("TERN_SETUP_REUSE", if reuse { "1" } else { "0" })
            .status()?;
        if !status.success() {
            return Err(io::Error::other("setup did not complete"));
        }
        if editors {
            let result = (|| {
                write_new(&stage.join("ternscript-editor.vsix"), EDITOR_VSIX)?;
                write_new(&stage.join("install-editors.ps1"), EDITOR_SETUP.as_bytes())?;
                let status = Command::new(&shell.0)
                    .env("PSModulePath", &shell.1)
                    .env("PSModuleAnalysisCachePath", stage.join("ModuleAnalysisCache"))
                    .env("TERN_SETUP_STAGE", &stage)
                    .env("TERN_EDITOR_SHA", EDITOR_SHA)
                    .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command",
                        "$ErrorActionPreference='Stop'; & ([scriptblock]::Create([IO.File]::ReadAllText((Join-Path $env:TERN_SETUP_STAGE 'install-editors.ps1')))) -Vsix (Join-Path $env:TERN_SETUP_STAGE 'ternscript-editor.vsix') -Sha256 $env:TERN_EDITOR_SHA"])
                    .status()?;
                if !status.success() {
                    return Err(io::Error::other("optional editor integration did not complete"));
                }
                Ok::<(), io::Error>(())
            })();
            if let Err(e) = result {
                eprintln!("Editor integration skipped: {e}. TernScript compiler remains installed.");
            }
        }
        Ok(())
    })();
    if let Err(e) = fs::remove_dir_all(&stage) {
        eprintln!("Could not remove temporary setup files: {e}");
    }
    outcome
}
fn main() {
    let mut reuse = false;
    let mut pause = true;
    let mut editors: Option<bool> = None;
    for arg in env::args().skip(1) {
        match arg.as_str() {
            "--reuse-configured-tools" => reuse = true,
            "--no-pause" => pause = false,
            "--editor-integration" => editors = Some(true),
            "--no-editor-integration" => editors = Some(false),
            "--help" => {
                println!("TernScript Setup 1.0.0\nInstalls for the current Windows user. Missing pinned tools are downloaded once.\nOptional: --reuse-configured-tools (trust the currently configured LLVM, WASI and Node)\nOptional: --editor-integration (install bundled extension in detected compatible editors)\nOptional: --no-editor-integration (skip editor extension)\nOptional: --no-pause");
                return;
            }
            _ => {
                eprintln!("Unknown setup option: {arg}");
                process::exit(2);
            }
        }
    }
    println!("TernScript Setup 1.0.0 | Windows x64");
    let editors = editors.unwrap_or_else(|| {
        if !pause || !io::stdin().is_terminal() {
            return false;
        }
        print!("Automatically install TernScript language extension and file icon in detected compatible editors? [Y/n] ");
        if io::stdout().flush().is_err() {
            return false;
        }
        let mut line = String::new();
        match io::stdin().read_line(&mut line) {
            Ok(n) if n > 0 => matches!(line.trim().to_ascii_lowercase().as_str(), "" | "y" | "yes"),
            _ => false,
        }
    });
    let result = run(reuse, editors);
    if let Err(e) = &result {
        eprintln!("Installation stopped: {e}");
    }
    if pause && io::stdin().is_terminal() {
        print!("Press Enter to close setup...");
        let _ = io::stdout().flush();
        let _ = io::stdin().read_line(&mut String::new());
    }
    process::exit(if result.is_ok() { 0 } else { 1 });
}
