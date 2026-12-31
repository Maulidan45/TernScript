# Windows-only native CLI smoke. No LLVM, administrator, network, or preexisting project required.
param([Parameter(Mandatory=$true)][string]$Program)
$ErrorActionPreference='Stop'
$exe=(Resolve-Path -LiteralPath $Program).Path
$root=Join-Path ([System.IO.Path]::GetTempPath()) ('tern-basic-test-'+[Guid]::NewGuid().ToString('N'))
[void](New-Item -ItemType Directory -Path $root)
$checks=0
function Invoke-Tern([string[]]$Argv,[bool]$Allow=$true) {
    $old=$ErrorActionPreference
    try {
        $ErrorActionPreference='Continue'
        $output=(& $exe @Argv 2>&1 | Out-String)
        $status=$LASTEXITCODE
    } finally { $ErrorActionPreference=$old }
    if (($status -eq 0) -ne $Allow) { throw "Unexpected status $status for $($Argv -join ' '): $output" }
    $script:checks++
    return $output
}
$junction=$null
Push-Location $root
try {
    Invoke-Tern @('--version') | Out-Null
    Invoke-Tern @('new','Demo','--template','basic') | Out-Null
    $main=Join-Path $root 'Demo\main.tern';$manifest=Join-Path $root 'Demo\ternscript.toml'
    if ((Get-Content -LiteralPath $main -Raw).Trim() -ne 'print("Hello, TernScript!")') { throw 'Unexpected starter source' }
    if ((Get-Content -LiteralPath $manifest -Raw) -notmatch 'name = "Demo"') { throw 'Wrong project name' }
    $before=(Get-FileHash -LiteralPath $main -Algorithm SHA256).Hash
    Invoke-Tern @('check',$main) | Out-Null
    Invoke-Tern @('new','Demo') $false | Out-Null
    Invoke-Tern @('init','Demo') $false | Out-Null
    if ((Get-FileHash -LiteralPath $main -Algorithm SHA256).Hash -ne $before) { throw 'Existing source changed' }
    [void](New-Item -ItemType Directory -Path 'Existing')
    Invoke-Tern @('init','Existing') | Out-Null
    Invoke-Tern @('check','Existing\main.tern') | Out-Null
    [void](New-Item -ItemType Directory -Path 'Here')
    Push-Location 'Here'
    try { Invoke-Tern @('init','.') | Out-Null; Invoke-Tern @('check','main.tern') | Out-Null } finally { Pop-Location }
    foreach($bad in @('NUL','Con','Lpt1','COM0','..','..\Escape','C:stream','a:stream','a.','a-b')) {
        Invoke-Tern @('new',$bad) $false | Out-Null
    }
    Invoke-Tern @('new','my-web','--template','fullstack','--backend-port','8097') | Out-Null
    foreach ($file in @('server.tern','ternscript.toml','ui/main.tern','ui/contracts.json','README.md','tern-dev.json')) {
        if (-not (Test-Path -LiteralPath (Join-Path 'my-web' $file))) { throw "Missing $file" }
    }
    if ((Get-Content -LiteralPath 'my-web/ternscript.toml' -Raw) -notmatch 'name = "my_web"') { throw 'Fullstack name normalization mismatch' }
    Invoke-Tern @('contracts','my-web/server.tern') | Out-Null
    Invoke-Tern @('check','my-web/ui/main.tern','--target','wasm') | Out-Null
    Invoke-Tern @('new','my-web','--template','fullstack') $false | Out-Null
    Invoke-Tern @('new','NUL','--template','fullstack') $false | Out-Null
    if (Test-Path -LiteralPath 'my-web/.tern-dev-store') { throw 'Scaffold created a database or dev store' }
    [void](New-Item -ItemType Directory -Path 'Target')
    Set-Content -LiteralPath 'Target\keep.txt' -Value 'original'
    $junction=Join-Path $root 'Redirect'
    [void](New-Item -ItemType Junction -Path $junction -Target (Join-Path $root 'Target'))
    Invoke-Tern @('init','Redirect') $false | Out-Null
    if ((Test-Path -LiteralPath 'Target\main.tern') -or (Get-Content -LiteralPath 'Target\keep.txt' -Raw).Trim() -ne 'original') { throw 'Junction target changed' }
    [System.IO.Directory]::Delete($junction);$junction=$null
    Write-Host "PASS $checks actual Windows native project scaffold CLI operations (no LLVM); no-overwrite and junction denial verified."
} finally {
    Pop-Location
    if ($junction -and (Test-Path -LiteralPath $junction)) { [System.IO.Directory]::Delete($junction) }
    # Do not recursively clean arbitrary unexpected contents. Retain and report
    # this unique disposable fixture path for the operator to inspect/delete.
    Write-Host "Test fixture: $root"
}
# A successful negative test may leave LASTEXITCODE nonzero.
# Reach success only after every assertion and cleanup completed.
exit 0
