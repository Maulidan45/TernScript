# Local PowerShell model checks; separate from native Windows setup acceptance.
param([string]$Setup=(Join-Path $PSScriptRoot '../scripts/setup-windows.ps1'))
$ErrorActionPreference='Stop'
$tokens=$null; $errors=$null
$ast=[System.Management.Automation.Language.Parser]::ParseFile($Setup,[ref]$tokens,[ref]$errors)
if ($errors.Count -ne 0) { throw ($errors | Out-String) }
foreach ($name in @('Rule','Regular-File','Check-Tool','Resolve-ConfiguredNode')) {
    $fn=$ast.Find({param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -ceq $name},$false)
    if (-not $fn) { throw "Missing helper: $name" }
    . ([scriptblock]::Create($fn.Extent.Text))
}
# Model PowerShell's real multiple-application Get-Command result without
# executing any Windows tool or touching a real installation.
$root=Join-Path ([IO.Path]::GetTempPath()) ('tern node test '+[guid]::NewGuid())
[void][IO.Directory]::CreateDirectory($root)
try {
    $first=Join-Path $root 'node.exe'
    $second=Join-Path $root 'other-node.exe'
    [IO.File]::WriteAllText($first,'fixture')
    [IO.File]::WriteAllText($second,'fixture')
    $script:commands=@([pscustomobject]@{Path=$first;Source=$first},[pscustomobject]@{Path=$second;Source=$second})
    function Get-Command { param($Name,$CommandType,$ErrorAction) $script:commands }
    Rule ([string](Get-Command node.exe -CommandType Application).Source -ne $first) 'old array-string regression fixture missing'
    Rule ((Resolve-ConfiguredNode '') -ceq $first) 'multiple application discovery failed'
    Rule ((Resolve-ConfiguredNode $second) -ceq $second) 'explicit configuration was ignored'
    Rule ((Regular-File $first 'Node.js') -ceq $first) 'space-containing path failed'
    $script:commands=@()
    $missing=$false
    try { $null=Resolve-ConfiguredNode '' } catch { $missing=$_.Exception.Message -match 'Node.js 26.12.1 was not found' }
    Rule $missing 'missing Node.js diagnostic failed'
    $missing=$false
    try { $null=Regular-File (Join-Path $root 'missing.exe') 'Wasm linker' } catch { $missing=$_.Exception.Message -match 'Wasm linker not found' }
    Rule $missing 'role-specific diagnostic failed'
    Write-Host 'PASS 5 PowerShell setup detection checks (model; not a native install)'
} finally { [IO.Directory]::Delete($root,$true) }
