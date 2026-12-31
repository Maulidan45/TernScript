# Optional, user-approved integration; uses only recognized standard editor CLI paths.
param([Parameter(Mandatory=$true)][string]$Vsix,[Parameter(Mandatory=$true)][string]$Sha256,[string]$OnlyEditor, [switch]$RequireInstalled)
$ErrorActionPreference='Stop'
function Safe-ArgumentPath([string]$p) {
    # Pass through cmd.exe only simple fixed absolute arguments. Spaces are quoted;
    # reject metacharacters, newline, and expansion syntax.
    return [IO.Path]::IsPathRooted($p) -and $p -notmatch '[\x00-\x1f"%!&|<>^]'
}
function Installed-TernVersion([string]$output) {
    if ($output -match '(?im)^ternscript\.ternscript@(\d+)\.(\d+)\.(\d+)(?:\s|$)') {
        return [version]::new([int]$Matches[1],[int]$Matches[2],[int]$Matches[3])
    }
    return $null
}
function Invoke-EditorCli([string]$cli,[string]$mode,[string]$package) {
    if (-not (Safe-ArgumentPath $cli)) { return @{Code=-1;Output=''} }
    $args='--list-extensions --show-versions'
    if ($mode -ceq 'uninstall-legacy') { $args='--uninstall-extension akalira.ternscript' }
    if ($mode -ceq 'install') {
        if (-not (Safe-ArgumentPath $package)) { return @{Code=-1;Output=''} }
        $args='--install-extension "'+$package+'"'
    }
    $cmd=Join-Path $env:SystemRoot 'System32/cmd.exe'
    if (-not [IO.File]::Exists($cmd)) { return @{Code=-1;Output=''} }
    $start=[Diagnostics.ProcessStartInfo]::new()
    $start.FileName=$cmd
    $start.Arguments='/d /s /c ""'+$cli+'" '+$args+'"'
    $start.UseShellExecute=$false
    $start.CreateNoWindow=$true
    $start.RedirectStandardOutput=$true
    $start.RedirectStandardError=$true
    $proc=$null
    try {
        $proc=[Diagnostics.Process]::Start($start)
        $output=$proc.StandardOutput.ReadToEndAsync()
        $err=$proc.StandardError.ReadToEndAsync()
        if (-not $proc.WaitForExit(60000)) { $proc.Kill(); return @{Code=-1;Output=''} }
        # Avoid hanging on an inherited pipe if a launcher leaves a child alive.
        if (-not $output.Wait(2000) -or -not $err.Wait(2000)) { return @{Code=-1;Output=''} }
        return @{Code=$proc.ExitCode;Output=$output.Result}
    } catch { return @{Code=-1;Output=''} }
    finally { if ($null -ne $proc) { $proc.Dispose() } }
}
function Get-EditorCandidates {
    $roots=@()
    if ($env:LOCALAPPDATA) { $roots+=Join-Path $env:LOCALAPPDATA 'Programs' }
    if ($env:ProgramFiles) { $roots+=$env:ProgramFiles }
    if (${env:ProgramFiles(x86)}) { $roots+=${env:ProgramFiles(x86)} }
    $layouts=@(
        @('code','Microsoft VS Code/bin/code.cmd'),
        @('code-insiders','Microsoft VS Code Insiders/bin/code-insiders.cmd'),
        @('codium','VSCodium/bin/codium.cmd'),
        @('cursor','Cursor/bin/cursor.cmd'),
        @('cursor','Cursor/resources/app/bin/cursor.cmd'),
        @('windsurf','Windsurf/bin/windsurf.cmd'),
        @('windsurf','Windsurf/resources/app/bin/windsurf.cmd'),
        @('antigravity','Antigravity IDE/bin/antigravity-ide.cmd'),
        @('antigravity','Antigravity IDE/resources/app/bin/antigravity-ide.cmd'),
        @('antigravity','Antigravity IDE/bin/antigravity.cmd'),
        @('antigravity','Antigravity IDE/resources/app/bin/antigravity.cmd'),
        @('antigravity','Antigravity/bin/antigravity.cmd'),
        @('antigravity','Antigravity/resources/app/bin/antigravity.cmd')
    )
    $seen=@{}
    foreach($root in $roots) {
        foreach($layout in $layouts) {
            $path=Join-Path $root $layout[1]
            if (-not (Safe-ArgumentPath $path) -or -not [IO.File]::Exists($path)) { continue }
            try {
                $item=Get-Item -LiteralPath $path -ErrorAction Stop
                $safe=($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -eq 0
                $dir=$item.Directory
                while($safe -and $null -ne $dir) {
                    $safe=($dir.Attributes -band [IO.FileAttributes]::ReparsePoint) -eq 0
                    $dir=$dir.Parent
                }
                if ($safe -and -not $seen.ContainsKey($item.FullName)) {
                    $seen[$item.FullName]=$true
                    [pscustomobject]@{Name=$layout[0];Path=$item.FullName}
                }
            } catch { continue }
        }
    }
}
function Migrate-TernLegacy([string]$name,[string]$path,[string]$package,[string]$output) {
    if ($output -notmatch '(?im)^akalira\.ternscript@(\d+)\.(\d+)\.(\d+)(?:\s|$)') { return }
    $legacy=[version]::new([int]$Matches[1],[int]$Matches[2],[int]$Matches[3])
    if ($legacy -gt [version]'0.1.83' -or (Installed-TernVersion $output) -lt [version]'0.1.84') { return }
    $removed=Invoke-EditorCli $path 'uninstall-legacy' $package
    if ($removed.Code -eq 0) {
        $current=Invoke-EditorCli $path 'list' $package
        if ($current.Code -eq 0 -and (Installed-TernVersion $current.Output) -ge [version]'0.1.84' -and $current.Output -notmatch '(?im)^akalira\.ternscript(?:@|\s|$)') {
            Write-Host "${name}: previous TernScript extension migrated."; return
        }
    }
    Write-Host "${name}: previous extension removal was not verified; new installation preserved."
}
function Install-TernEditor([string]$name,[string]$path,[string]$package) {
    $version=[version]'0.1.84'
    $r=Invoke-EditorCli $path 'list' $package
    if ($r.Code -ne 0) { Write-Host "${name}: extension CLI unavailable; skipped."; return $false }
    $existing=Installed-TernVersion $r.Output
    if ($null -ne $existing -and $existing -ge $version) {
        Migrate-TernLegacy $name $path $package $r.Output
        Write-Host "${name}: TernScript already installed ($existing); skipped."; return $false
    }
    if ($null -eq $existing -and $r.Output -match '(?im)^ternscript\.ternscript(?:@|\s|$)') {
        Write-Host "${name}: unknown existing version; skipped rather than overwrite."; return $false
    }
    $r=Invoke-EditorCli $path 'install' $package
    if ($r.Code -eq 0) {
        $r=Invoke-EditorCli $path 'list' $package
        $installed=Installed-TernVersion $r.Output
        if ($r.Code -eq 0 -and $null -ne $installed -and $installed -ge $version) {
            Migrate-TernLegacy $name $path $package $r.Output
            Write-Host "${name}: TernScript extension installed and verified."; return $true
        }
    }
    Write-Host "${name}: extension installation not verified; compiler remains ready."
    return $false
}
if (-not (Safe-ArgumentPath $Vsix) -or -not [IO.File]::Exists($Vsix) -or $Sha256 -notmatch '^[a-fA-F0-9]{64}$') { throw 'Invalid bundled editor extension.' }
if ((Get-Item -LiteralPath $Vsix).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Reparse extension package denied.' }
if ((Get-FileHash -LiteralPath $Vsix -Algorithm SHA256).Hash -ine $Sha256) { throw 'Bundled editor extension checksum mismatch.' }
$editors=@(Get-EditorCandidates | Where-Object { -not $OnlyEditor -or $_.Name -ceq $OnlyEditor }); $installed=0; $verified=0
foreach ($editor in $editors) {
    if (Install-TernEditor $editor.Name $editor.Path $Vsix) { $installed++ }
    if ($RequireInstalled) {
        $check=Invoke-EditorCli $editor.Path 'list' $Vsix
        $version=Installed-TernVersion $check.Output
        if ($check.Code -eq 0 -and $null -ne $version -and $version -ge [version]'0.1.84') { $verified++ }
    }
}
if ($editors.Count -eq 0) { Write-Host 'No supported editor CLI found. No editor settings changed.' }
Write-Host "Editor integration: detected=$($editors.Count), installed=$installed."
if ($RequireInstalled) {
    if ($verified -lt 1) { throw 'TernScript extension could not be verified in the requested editor. Compiler was not changed.' }
    Write-Host "TernScript editor extension verified in $verified compatible installation(s). Restart the editor."
}
