# Configure only the current PowerShell process, after selecting trusted tools.
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][string]$LlvmRoot,
    [string]$WasmLlvmRoot
)
$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT' -or [Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString() -ne 'X64') {
    throw 'Native Windows x64 required.'
}
function Require-File([string]$Root,[string]$Relative) {
    if (-not [IO.Path]::IsPathFullyQualified($Root)) { throw 'Choose an absolute trusted toolchain directory.' }
    $path = [IO.Path]::GetFullPath((Join-Path $Root $Relative))
    $item = Get-Item -LiteralPath $path -ErrorAction Stop
    if ($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw 'Expected a regular executable, not a reparse point.' }
    return $path
}
function Require-Version([string]$Exe,[string]$Pattern) {
    $result = @(& $Exe --version)
    if ($LASTEXITCODE -ne 0 -or @($result).Count -eq 0 -or $result[0] -notmatch $Pattern) { throw 'Incompatible tool version. Expected the pinned release.' }
}
$compiler = Require-File $PSScriptRoot 'ternscript.exe'
$clang = Require-File $LlvmRoot 'bin/clang.exe'
Require-Version $compiler '^ternscript (?:0\.1\.0-beta\.[0-9]{1,5}|1\.0\.0(?:-rc\.[0-9]{1,5})?)$'
Require-Version $clang 'clang version 19\.1\.7(?:\s|$)'
$wasmClang = $null; $wasmLd = $null
if ($WasmLlvmRoot) {
    $wasmClang = Require-File $WasmLlvmRoot 'bin/clang.exe'
    $wasmLd = Require-File $WasmLlvmRoot 'bin/wasm-ld.exe'
    Require-Version $wasmClang 'clang version (?:19\.1\.7|20\.1\.8)(?:\s|$)'
    Require-Version $wasmLd 'LLD (?:19\.1\.7|20\.1\.8)(?:\s|$)'
    $cv=([string](@(& $wasmClang --version)[0])) -replace '^.*clang version ([0-9.]+).*$','$1'
    $lv=([string](@(& $wasmLd --version)[0])) -replace '^.*LLD ([0-9.]+).*$','$1'
    if ($cv -cne $lv) { throw 'Wasm compiler and linker version mismatch.' }
}
# Publish only once all evidence passes; never change machine/user PATH.
$env:TERN_CLANG = $clang
if ($wasmClang) { $env:TERN_WASM_CLANG = $wasmClang; $env:TERN_WASM_LD = $wasmLd }
$parts = @($env:PATH -split ';' | Where-Object { $_ -and $_ -ine $PSScriptRoot })
$env:PATH = (@($PSScriptRoot) + $parts) -join ';'
Write-Output "TernScript active for this PowerShell window. Try ternscript --version."
