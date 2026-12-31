# Exercise the actual setup helper on the available PowerShell and filesystem.
# Native Windows PowerShell 5.1 acceptance still requires a Windows run.
param([string]$Setup=(Join-Path $PSScriptRoot '../scripts/setup-windows.ps1'))
$ErrorActionPreference='Stop'
$tokens=$null; $errors=$null
$ast=[System.Management.Automation.Language.Parser]::ParseFile($Setup,[ref]$tokens,[ref]$errors)
if ($errors.Count -ne 0) { throw ($errors | Out-String) }
foreach($name in @('Rule','Regular-File','Publish-SetupFile')) {
    $fn=$ast.Find({param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -ceq $name},$false)
    if (-not $fn) { throw "Missing helper: $name" }
    . ([scriptblock]::Create($fn.Extent.Text))
}
$root=Join-Path ([IO.Path]::GetTempPath()) ('tern setup publication '+[guid]::NewGuid())
[void][IO.Directory]::CreateDirectory($root)
try {
    $source=Join-Path $root 'source.tmp'
    $dest=Join-Path $root 'ternscript.config'
    $backup=Join-Path $root 'backup.bak'
    [IO.File]::WriteAllText($source,'old')
    Publish-SetupFile $source $dest $backup
    Rule ([IO.File]::ReadAllText($dest) -ceq 'old' -and -not [IO.File]::Exists($source) -and -not [IO.File]::Exists($backup)) 'New install failed.'
    [IO.File]::WriteAllText($source,'new')
    Publish-SetupFile $source $dest $backup
    Rule ([IO.File]::ReadAllText($dest) -ceq 'new' -and [IO.File]::ReadAllText($backup) -ceq 'old' -and -not [IO.File]::Exists($source)) 'Upgrade/backup failed.'
    [IO.File]::Delete($backup)
    [IO.File]::WriteAllText($source,'new')
    Publish-SetupFile $source $dest $backup
    Rule ([IO.File]::ReadAllText($dest) -ceq 'new' -and -not [IO.File]::Exists($backup) -and -not [IO.File]::Exists($source)) 'Identical reinstall failed.'
    [IO.File]::WriteAllText($source,'next')
    [IO.File]::WriteAllText($backup,'keep')
    $denied=$false
    try { Publish-SetupFile $source $dest $backup } catch { $denied=$_.Exception.Message -match 'backup already exists' }
    Rule ($denied -and [IO.File]::ReadAllText($source) -ceq 'next' -and [IO.File]::ReadAllText($dest) -ceq 'new' -and [IO.File]::ReadAllText($backup) -ceq 'keep') 'Backup collision must fail closed.'
    $denied=$false
    try { Publish-SetupFile $source $dest (Join-Path $root 'nonexistent/elsewhere.bak') } catch { $denied=$_.Exception.Message -match 'one directory' }
    Rule ($denied -and [IO.File]::ReadAllText($dest) -ceq 'new') 'Cross-directory backup must be denied.'
    $denied=$false
    try { Publish-SetupFile $source $dest '' } catch { $denied=$_.Exception.Message -match 'absolute' }
    Rule $denied 'Missing backup path must be denied.'
    Write-Host 'PASS 6 actual PowerShell file-publication checks (not native Windows acceptance).'
} finally { [IO.Directory]::Delete($root,$true) }
