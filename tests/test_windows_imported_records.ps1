# Actual Windows compiler frontend check; does not require LLVM or administrator.
param([Parameter(Mandatory=$true)][string]$Program)
$ErrorActionPreference='Stop'
$exe=(Resolve-Path -LiteralPath $Program).Path
$root=Join-Path ([System.IO.Path]::GetTempPath()) ('tern-import-record-'+[Guid]::NewGuid().ToString('N'))
[void](New-Item -ItemType Directory -Path $root)
$utf8=[System.Text.UTF8Encoding]::new($false)
$checks=0
function Check-Tern([string]$source,[bool]$Allow,[string]$Expected='') {
    $main=Join-Path $root 'main.tern'
    [System.IO.File]::WriteAllText($main,$source,$utf8)
    $old=$ErrorActionPreference
    try {
        $ErrorActionPreference='Continue'
        $output=(& $exe check $main 2>&1 | Out-String)
        $status=$LASTEXITCODE
    } finally { $ErrorActionPreference=$old }
    if (($status -eq 0) -ne $Allow -or ($Expected -and !$output.Contains($Expected))) { throw "Unexpected status $status`: $output" }
    $script:checks++
}
try {
    [System.IO.File]::WriteAllText((Join-Path $root 'model.tern'),"pub struct Pair { left:Int,right:Int }`nstruct Private { x:Int }`npub fn total(p:Pair)->Int=p.left+p.right`n",$utf8)
    [System.IO.File]::WriteAllText((Join-Path $root 'different.tern'),"pub struct Pair { left:Int,right:Int }`n",$utf8)
    Check-Tern "use model as m`nuse model as n`nlet p:m.Pair=m.Pair(left:19,right:23)`nlet value:Option<n.Pair> = Some(p)`nmatch value {`n Some(q)=>print(n.total(q))`n None=>print(0)`n}" $true
    Check-Tern "use model as m`nlet p:m.Private=1" $false 'does not export record Private'
    Check-Tern "use model as m`nuse different as d`nlet p:m.Pair=d.Pair(left:19,right:23)" $false 'TERN-E0201'
    Check-Tern "let p:unknown.Pair=1" $false 'module alias unknown has not been imported'
    Write-Host "PASS $checks actual Windows public struct import frontend checks."
} finally { Write-Host "Test fixture: $root" }
# A successful negative test may leave LASTEXITCODE nonzero.
# Reach success only after every assertion and cleanup completed.
exit 0
