# PowerShell model test. Actual Windows editor software is not required.
$ErrorActionPreference='Stop'
$tokens=$null;$errors=$null
$ast=[System.Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot '../scripts/install-editors-windows.ps1'),[ref]$tokens,[ref]$errors)
if ($errors.Count) { throw ($errors|Out-String) }
foreach($name in @('Safe-ArgumentPath','Installed-TernVersion','Get-EditorCandidates','Migrate-TernLegacy','Install-TernEditor')) {
    $fn=$ast.Find({param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -ceq $name},$false)
    if (-not $fn) { throw "Missing helper $name" }; . ([scriptblock]::Create($fn.Extent.Text))
}
function Verify([bool]$ok,[string]$label) { if (-not $ok) { throw $label } }
$absolute=Join-Path ([IO.Path]::GetTempPath()) 'path with spaces'
Verify (Safe-ArgumentPath $absolute) 'space path'
Verify (-not (Safe-ArgumentPath ($absolute+'%PATH%'))) 'expansion path accepted'
Verify (-not (Safe-ArgumentPath ($absolute+'&bad'))) 'metacharacter path accepted'
Verify ((Installed-TernVersion "other.ext@1.0.0`nternscript.ternscript@0.1.84") -eq [version]'0.1.84') 'version parsing'
$script:version=[version]'0.1.82';$script:count=0;$script:listFail=$false;$script:installFail=$false
function Invoke-EditorCli([string]$cli,[string]$mode,[string]$pkg) {
    if ($mode -eq 'list') {
        if ($script:listFail) { return @{Code=2;Output=''} }
        return @{Code=0;Output="ternscript.ternscript@$script:version"}
    }
    $script:count++
    if ($script:installFail) { return @{Code=1;Output=''} }
    $script:version=[version]'0.1.84';return @{Code=0;Output=''}
}
Verify (Install-TernEditor 'code' $absolute $absolute) 'old version upgrade'
Verify ($script:count -eq 1) 'expected one install'
Verify (-not (Install-TernEditor 'code' $absolute $absolute)) 'repeat unexpectedly installed'
$script:version=[version]'0.2.0'
Verify (-not (Install-TernEditor 'code' $absolute $absolute)) 'newer overwritten'
$script:listFail=$true
Verify (-not (Install-TernEditor 'cursor' $absolute $absolute)) 'unsupported CLI used'
$script:listFail=$false;$script:installFail=$true;$script:version=[version]'0.1.82'
Verify (-not (Install-TernEditor 'windsurf' $absolute $absolute)) 'failed install reported success'
# Test exact legacy migration after verifying the new independent ID.
$script:newPresent=$false;$script:legacyPresent=$true;$script:removeCount=0;$script:failNew=$false
function Invoke-EditorCli([string]$cli,[string]$mode,[string]$pkg) {
    if ($mode -eq 'list') {
        $list=@('other.vendor@1.0.0')
        if ($script:newPresent) { $list+='ternscript.ternscript@0.1.84' }
        if ($script:legacyPresent) { $list+='akalira.ternscript@0.1.83' }
        return @{Code=0;Output=($list -join "`n")}
    }
    if ($mode -eq 'install') {
        if ($script:failNew) { return @{Code=2;Output=''} }
        $script:newPresent=$true; return @{Code=0;Output=''}
    }
    if ($mode -eq 'uninstall-legacy') {
        if (-not $script:newPresent) { throw 'Legacy removed before verified new install' }
        $script:legacyPresent=$false; $script:removeCount++; return @{Code=0;Output=''}
    }
    throw 'unexpected command'
}
Verify (Install-TernEditor 'code' $absolute $absolute) 'legacy migration install'
Verify ($script:removeCount -eq 1 -and -not $script:legacyPresent) 'migration removal count'
$script:newPresent=$false;$script:legacyPresent=$true;$script:failNew=$true
Verify (-not (Install-TernEditor 'code' $absolute $absolute)) 'failed new install reported success'
Verify ($script:legacyPresent -and $script:removeCount -eq 1) 'legacy removed on failed install'
$root=Join-Path ([IO.Path]::GetTempPath()) ('tern editor detection '+[guid]::NewGuid())
try {
    $env:LOCALAPPDATA=$root; $env:ProgramFiles=Join-Path $root 'global'; ${env:ProgramFiles(x86)}=''
    $foundPath=Join-Path $root 'Programs/Microsoft VS Code/bin/code.cmd'
    [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($foundPath))
    [IO.File]::WriteAllText($foundPath,'fixture')
    $found=@(Get-EditorCandidates)
    Verify ($found.Count -eq 1 -and $found[0].Name -eq 'code' -and $found[0].Path -eq $foundPath) 'known layout detection'
    Verify (@(Get-EditorCandidates | Where-Object Name -eq 'antigravity').Count -eq 0) 'absent editor detection'
    $ag=Join-Path $root 'Programs/Antigravity IDE/bin/antigravity-ide.cmd'
    [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($ag))
    [IO.File]::WriteAllText($ag,'fixture')
    $found=@(Get-EditorCandidates | Where-Object Name -eq 'antigravity')
    Verify ($found.Count -eq 1 -and $found[0].Path -eq $ag) 'Antigravity IDE v2 layout detection'
} finally { [IO.Directory]::Delete($root,$true) }
Write-Host 'PASS 17 PowerShell editor model checks; native Windows GUI not tested.' 
