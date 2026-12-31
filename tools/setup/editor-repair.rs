//! One-click, current-user editor integration repair; no compiler/toolchain install.
use std::{env, fs, io::{self, IsTerminal, Write}, path::{Path,PathBuf}, process::{self,Command}, time::{SystemTime,UNIX_EPOCH}};
const VSIX: &[u8] = include_bytes!(env!("TERN_SETUP_EDITOR_VSIX"));
const SHA: &str = env!("TERN_SETUP_EDITOR_SHA");
const SCRIPT: &str = include_str!("../../scripts/install-editors-windows.ps1");
fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut f=fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    f.write_all(bytes)?; f.sync_all()
}
fn repair() -> io::Result<()> {
    let local=PathBuf::from(env::var_os("LOCALAPPDATA").ok_or_else(||io::Error::other("LOCALAPPDATA missing"))?);
    if !local.is_absolute() || !local.is_dir() { return Err(io::Error::other("invalid local application folder")); }
    let stamp=SystemTime::now().duration_since(UNIX_EPOCH).map_err(io::Error::other)?.as_nanos();
    let stage=local.join(format!("TernScript-editor-repair-{}-{stamp}",process::id()));
    fs::create_dir(&stage)?;
    let result=(|| {
        write_new(&stage.join("ternscript-editor.vsix"),VSIX)?;
        write_new(&stage.join("install-editors.ps1"),SCRIPT.as_bytes())?;
        let system=PathBuf::from(env::var_os("SystemRoot").ok_or_else(||io::Error::other("SystemRoot missing"))?);
        let mut shells=vec![system.join("System32/WindowsPowerShell/v1.0/powershell.exe")];
        if let Some(p)=env::var_os("ProgramFiles") { shells.push(PathBuf::from(p).join("PowerShell/7/pwsh.exe")); }
        let (shell,modules)=shells.into_iter().find_map(|p| {
            if !p.is_absolute() || !p.is_file() { return None; }
            let modules=p.parent()?.join("Modules");
            if !modules.is_dir() { return None; }
            let check=Command::new(&p).env("PSModulePath",&modules).env("PSModuleAnalysisCachePath",stage.join("ModuleAnalysisCache"))
                .args(["-NoLogo","-NoProfile","-NonInteractive","-Command","$ErrorActionPreference='Stop'; Import-Module Microsoft.PowerShell.Security -ErrorAction Stop; Get-Command Get-FileHash -ErrorAction Stop | Out-Null"])
                .output().ok()?;
            if check.status.success(){Some((p,modules))}else{None}
        }).ok_or_else(||io::Error::other("No trusted PowerShell built-in modules available"))?;
        let status=Command::new(&shell).env("PSModulePath",&modules)
            .env("PSModuleAnalysisCachePath",stage.join("ModuleAnalysisCache"))
            .env("TERN_SETUP_STAGE",&stage).env("TERN_EDITOR_SHA",SHA)
            .args(["-NoLogo","-NoProfile","-NonInteractive","-Command","$ErrorActionPreference='Stop'; & ([scriptblock]::Create([IO.File]::ReadAllText((Join-Path $env:TERN_SETUP_STAGE 'install-editors.ps1')))) -Vsix (Join-Path $env:TERN_SETUP_STAGE 'ternscript-editor.vsix') -Sha256 $env:TERN_EDITOR_SHA -OnlyEditor antigravity -RequireInstalled"])
            .status()?;
        if status.success(){Ok(())}else{Err(io::Error::other("Antigravity extension was not verified"))}
    })();
    if let Err(e)=fs::remove_dir_all(&stage){eprintln!("Temporary files could not be removed: {e}");}
    result
}
fn main(){
    let mut pause=true;
    for arg in env::args().skip(1) {
        match arg.as_str() {
            "--no-pause"=>pause=false,
            "--help"=>{println!("TernScript Antigravity editor repair. No compiler or toolchain changes. Optional --no-pause.");return;}
            _=>{eprintln!("Unknown option: {arg}");process::exit(2);}
        }
    }
    println!("TernScript | Antigravity IDE editor repair");
    println!("Installs only the bundled TernScript language extension. No LLVM, WASI or Node download.");
    let r=repair();
    match &r{Ok(())=>println!("SUCCESS: Restart Antigravity IDE and open a .tern file."),Err(e)=>eprintln!("REPAIR NOT CONFIRMED: {e}. Please share this output.")}
    if pause && io::stdin().is_terminal(){print!("Press Enter to close...");let _=io::stdout().flush();let _=io::stdin().read_line(&mut String::new());}
    process::exit(if r.is_ok(){0}else{1});
}
