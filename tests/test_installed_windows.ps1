# One compact exact-package smoke for actual native Windows. No downloads or global changes.
[CmdletBinding()]
param(
  [Parameter(Mandatory=$true)][string]$Compiler,
  [Parameter(Mandatory=$true)][string]$ExpectedVersion,
  [Parameter(Mandatory=$true)][string]$Clang
)
$ErrorActionPreference='Stop'
if($env:OS -ne 'Windows_NT'){throw 'Native Windows required'}
$Compiler=(Resolve-Path -LiteralPath $Compiler).Path
$Clang=(Resolve-Path -LiteralPath $Clang).Path
$pkg=[IO.Path]::GetDirectoryName($Compiler)
$work=Join-Path ([IO.Path]::GetTempPath()) ('tern-smoke-'+[Guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($work)
$old=$env:TERN_CLANG
$oldRuntime=$env:TERN_WIN_CORE_LIB
$oldBackend=$env:TERN_WIN_BACKEND_LIB
$oldGrant=$env:TERN_ALLOW_DB
$checks=0
function Invoke-Checked([string]$Program,[string[]]$Arguments) {
    $output=(& $Program @Arguments | Out-String).Trim()
    if($LASTEXITCODE -ne 0){throw "Unexpected exit $LASTEXITCODE : $Program"}
    $script:checks++
    return $output
}
try {
    $env:TERN_CLANG=$Clang
    $env:TERN_WIN_CORE_LIB=Join-Path $pkg 'libtern_win_core_windows_x86_64.a'
    if((Invoke-Checked $Compiler @('--version')) -cne "ternscript $ExpectedVersion"){throw 'Wrong version'}
    $doctor=Invoke-Checked $Compiler @('doctor','--format','json')
    [void]($doctor|ConvertFrom-Json)
    foreach($case in @(@('examples/hello.tern','Hello, World!'),@('tests/fixtures/text_float/main.tern','42.5'))) {
        $src=Join-Path $pkg $case[0]
        if((Invoke-Checked $Compiler @('check',$src)) -ne 'Check passed'){throw 'Check failed'}
        $out=Join-Path $work (([Guid]::NewGuid().ToString('N'))+'.exe')
        [void](Invoke-Checked $Compiler @('build',$src,'--profile','size','-o',$out))
        if((Invoke-Checked $out @()) -cne $case[1]){throw 'Native program output mismatch'}
    }
    # Full package uses only its verified sibling archive, not the CI build tree.
    if (Test-Path (Join-Path $pkg 'libtern_full_windows_x86_64.a')) {
        Remove-Item Env:TERN_WIN_BACKEND_LIB -ErrorAction SilentlyContinue
        $src=Join-Path $pkg 'examples/terndb/main.tern'
        $out=Join-Path $work 'installed-sqlite.exe'
        [void](Invoke-Checked $Compiler @('build',$src,'--profile','size','-o',$out))
        Remove-Item Env:TERN_ALLOW_DB -ErrorAction SilentlyContinue
        $previous=$PSNativeCommandUseErrorActionPreference
        $PSNativeCommandUseErrorActionPreference=$false
        & $out 2>$null | Out-Null
        if ($LASTEXITCODE -ne 72) { throw 'SQLite package missing-grant denial failed' }
        $PSNativeCommandUseErrorActionPreference=$previous
        $checks++
        $env:TERN_ALLOW_DB='memory'
        if((((Invoke-Checked $out @()) -split '\r?\n') -join ',') -cne '60,1'){throw 'Installed SQLite output mismatch'}
    }
    Write-Output "PASS $checks actual native Windows x64 installed compiler, doctor, Hello, Float and optional backend build/run operations."
} finally {
    $env:TERN_CLANG=$old
    $env:TERN_WIN_CORE_LIB=$oldRuntime
    $env:TERN_WIN_BACKEND_LIB=$oldBackend
    $env:TERN_ALLOW_DB=$oldGrant
    if([IO.Directory]::Exists($work)){[IO.Directory]::Delete($work,$true)}
}
