# Offline native Windows x64 install. Does not download, change PATH or require admin.
[CmdletBinding()]
param(
  [Parameter(Mandatory=$true)][string]$Archive,
  [Parameter(Mandatory=$true)][ValidatePattern('^[a-fA-F0-9]{64}$')][string]$Sha256,
  [Parameter(Mandatory=$true)][string]$Root
)
$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT' -or -not [Environment]::Is64BitProcess -or
    [Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString() -ne 'X64') {
    throw 'Native Windows x64 PowerShell required; no WSL.'
}
Add-Type -AssemblyName System.IO.Compression
function Assert-Rule([bool]$Condition,[string]$Message) {
    if (-not $Condition) { throw "TernScript install denied: $Message" }
}
function Hex([byte[]]$Data) {
    return ([BitConverter]::ToString($Data).Replace('-','').ToLowerInvariant())
}
$Root = [IO.Path]::GetFullPath($Root)
Assert-Rule ([IO.Directory]::Exists($Root)) 'create an owner-private installation root first'
$dir = [IO.DirectoryInfo]::new($Root)
while ($null -ne $dir) {
    Assert-Rule (($dir.Attributes -band [IO.FileAttributes]::ReparsePoint) -eq 0) 'root must not traverse reparse points'
    $dir = $dir.Parent
}
$identity = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$acl = Get-Acl -LiteralPath $Root
Assert-Rule ($acl.GetOwner([Security.Principal.SecurityIdentifier]).Value -eq $identity) 'root must be owned by this account'
$trusted = @($identity, 'S-1-5-18', 'S-1-5-32-544')
$writes = [Security.AccessControl.FileSystemRights]::WriteData -bor
          [Security.AccessControl.FileSystemRights]::AppendData -bor
          [Security.AccessControl.FileSystemRights]::Delete -bor
          [Security.AccessControl.FileSystemRights]::DeleteSubdirectoriesAndFiles -bor
          [Security.AccessControl.FileSystemRights]::ChangePermissions -bor
          [Security.AccessControl.FileSystemRights]::TakeOwnership
foreach ($rule in $acl.GetAccessRules($true,$true,[Security.Principal.SecurityIdentifier])) {
    if ($rule.AccessControlType -eq [Security.AccessControl.AccessControlType]::Allow -and
        $rule.IdentityReference.Value -notin $trusted -and
        ($rule.FileSystemRights -band $writes) -ne 0) {
        throw 'TernScript install denied: root grants write access to another principal'
    }
}
$archivePath = [IO.Path]::GetFullPath($Archive)
Assert-Rule ([IO.File]::Exists($archivePath)) 'archive not found'
Assert-Rule (([IO.File]::GetAttributes($archivePath) -band [IO.FileAttributes]::ReparsePoint) -eq 0) 'archive reparse point denied'
$stream = [IO.File]::Open($archivePath,[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::Read)
$stage = $null
$zip = $null
$sha = [Security.Cryptography.SHA256]::Create()
try {
    Assert-Rule ($stream.Length -gt 0 -and $stream.Length -le 256MB) 'archive size limit'
    Assert-Rule ((Hex ($sha.ComputeHash($stream))) -eq $Sha256.ToLowerInvariant()) 'archive SHA256 mismatch'
    $stream.Position = 0
    $zip = [IO.Compression.ZipArchive]::new($stream,[IO.Compression.ZipArchiveMode]::Read,$true)
    Assert-Rule ($zip.Entries.Count -gt 0 -and $zip.Entries.Count -le 10000) 'file-count limit'
    $files = [Collections.Generic.Dictionary[string,IO.Compression.ZipArchiveEntry]]::new([StringComparer]::OrdinalIgnoreCase)
    [long]$total = 0
    foreach ($entry in $zip.Entries) {
        $name = $entry.FullName
        $parts = $name.Split('/')
        Assert-Rule ($name.Length -le 512 -and $parts.Count -le 16) 'archive path limit'
        foreach ($part in $parts) {
            Assert-Rule ($part -cmatch '^[A-Za-z0-9._+@-]{1,128}$' -and $part -notin @('.','..') -and
              -not $part.EndsWith('.') -and $part -notmatch '^(CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])(?:\.|$)') 'unsafe path segment'
        }
        $mode = ($entry.ExternalAttributes -shr 16) -band 0xFFFF
        Assert-Rule (($mode -band 0xF000) -eq 0x8000) 'nonregular archive member'
        Assert-Rule (-not $files.ContainsKey($name)) 'duplicate case-insensitive path'
        $total += $entry.Length
        Assert-Rule ($entry.Length -ge 0 -and $entry.Length -le 128MB -and $total -le 512MB) 'expanded archive size limit'
        $files.Add($name,$entry)
    }
    foreach ($required in @('ternscript.exe','PROFILE.json','SHA256SUMS','LICENSE','libtern_win_core_windows_x86_64.a')) {
        Assert-Rule ($files.ContainsKey($required)) "required member $required missing"
    }
    foreach ($name in $files.Keys) {
        $parts=$name.Split('/')
        for ($n=1;$n -lt $parts.Count;$n++) {
            $prefix=($parts[0..($n-1)] -join '/')
            Assert-Rule (-not $files.ContainsKey($prefix)) 'file-directory conflict'
        }
    }
    function Read-Meta([string]$Name,[long]$Limit) {
        Assert-Rule ($files[$Name].Length -le $Limit) 'metadata limit'
        $entry=$files[$Name]
        $stream=$entry.Open()
        $memory=[IO.MemoryStream]::new()
        $buffer=[byte[]]::new(65536)
        [long]$written=0
        try {
            while (($n=$stream.Read($buffer,0,$buffer.Length)) -gt 0) {
                $written+=$n
                Assert-Rule ($written -le $Limit -and $written -le $entry.Length) 'metadata actual bytes exceed declared limit'
                $memory.Write($buffer,0,$n)
            }
            Assert-Rule ($written -eq $entry.Length) 'metadata length mismatch'
            return [Text.UTF8Encoding]::new($false,$true).GetString($memory.ToArray())
        } finally { $stream.Dispose();$memory.Dispose() }
    }
    $profile= (Read-Meta 'PROFILE.json' 65536) | ConvertFrom-Json
    Assert-Rule ($profile.target -is [string] -and $profile.profile -is [string] -and $profile.version -is [string] -and
                 $profile.target -ceq 'windows-x86_64' -and $profile.profile -cin @('core','backend') -and
                 $profile.version -cmatch '^ternscript (?:0\.1\.0-(?:alpha|beta)\.[0-9]{1,5}|1\.0\.0(?:-rc\.[0-9]{1,5})?)$') 'wrong target or version'
    if ($profile.profile -ceq 'backend') {
        Assert-Rule ($files.ContainsKey('libtern_full_windows_x86_64.a')) 'backend archive missing'
    } else {
        Assert-Rule (-not $files.ContainsKey('libtern_full_windows_x86_64.a')) 'unexpected backend archive in core'
    }
    $version=$profile.version.Substring(11)
    $final=Join-Path $Root ($version+'-windows-x86_64-'+$profile.profile)
    Assert-Rule (-not ([IO.Directory]::Exists($final) -or [IO.File]::Exists($final))) 'version already installed'
    $sums=[Collections.Generic.Dictionary[string,string]]::new([StringComparer]::OrdinalIgnoreCase)
    foreach ($line in ((Read-Meta 'SHA256SUMS' 2MB) -split '\r?\n')) {
        if ($line.Length -eq 0) { continue }
        Assert-Rule ($line -cmatch '^([0-9a-f]{64})  (.+)$') 'invalid checksum manifest'
        $h=$Matches[1];$name=$Matches[2]
        Assert-Rule ($files.ContainsKey($name) -and -not $sums.ContainsKey($name) -and $name -cne 'SHA256SUMS') 'invalid manifest member'
        $sums.Add($name,$h)
    }
    Assert-Rule ($sums.Count -eq ($files.Count - 1)) 'manifest must cover exact members'
    $stage=Join-Path $Root ('.tern-install-'+[Guid]::NewGuid().ToString('N'))
    [void][IO.Directory]::CreateDirectory($stage)
    foreach ($name in $files.Keys) {
        $dest=Join-Path $stage ($name.Replace('/','\'))
        [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($dest))
        $src=$files[$name].Open()
        try {
            $dst=[IO.File]::Open($dest,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
            $buffer=[byte[]]::new(65536)
            [long]$written=0
            try {
                while (($n=$src.Read($buffer,0,$buffer.Length)) -gt 0) {
                    $written+=$n
                    Assert-Rule ($written -le $files[$name].Length -and $written -le 128MB) 'actual bytes exceed declared member bound'
                    $dst.Write($buffer,0,$n)
                }
                Assert-Rule ($written -eq $files[$name].Length) 'member size mismatch'
                $dst.Flush($true)
            } finally { $dst.Dispose() }
        } finally { $src.Dispose() }
        if ($name -cne 'SHA256SUMS') {
            Assert-Rule ((Get-FileHash -LiteralPath $dest -Algorithm SHA256).Hash.ToLowerInvariant() -eq $sums[$name]) 'member SHA256 mismatch'
        }
    }
    $compiler=Join-Path $stage 'ternscript.exe'
    $actual=(& $compiler --version | Out-String).Trim()
    Assert-Rule ($LASTEXITCODE -eq 0 -and $actual -ceq $profile.version) 'compiler startup/version mismatch'
    # Same-volume directory move, which refuses an existing destination.
    [IO.Directory]::Move($stage,$final)
    $stage=$null
    Write-Output (Join-Path $final 'ternscript.exe')
} finally {
    if ($null -ne $zip) { $zip.Dispose() }
    $stream.Dispose()
    $sha.Dispose()
    if ($null -ne $stage -and [IO.Directory]::Exists($stage)) {
        [IO.Directory]::Delete($stage,$true)
    }
}
