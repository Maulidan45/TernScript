# Embedded in the native TernScript Setup executable.
# No administrator, global PATH changes, execution-policy bypass, or scripts
# fetched from the internet. Only fixed official tool archives are downloaded.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
if ($env:OS -ne 'Windows_NT' -or -not [Environment]::Is64BitProcess) {
    throw 'Native Windows x64 is required.'
}
Import-Module Microsoft.PowerShell.Security -ErrorAction Stop
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
function Rule([bool]$ok,[string]$message) { if (-not $ok) { throw $message } }
function Private-Directory([string]$path) {
    $full = [IO.Path]::GetFullPath($path)
    if (-not [IO.Directory]::Exists($full)) { [void][IO.Directory]::CreateDirectory($full) }
    $item = [IO.DirectoryInfo]::new($full)
    while ($null -ne $item) {
        Rule (($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -eq 0) 'Installation path must not traverse reparse points.'
        $item = $item.Parent
    }
    $sid=[Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    $acl=Get-Acl -LiteralPath $full
    Rule ($acl.GetOwner([Security.Principal.SecurityIdentifier]).Value -eq $sid) 'Installation directory must be owned by this user.'
    $trusted=@($sid,'S-1-5-18','S-1-5-32-544')
    $writes=[Security.AccessControl.FileSystemRights]::WriteData -bor [Security.AccessControl.FileSystemRights]::AppendData -bor [Security.AccessControl.FileSystemRights]::Delete -bor [Security.AccessControl.FileSystemRights]::DeleteSubdirectoriesAndFiles -bor [Security.AccessControl.FileSystemRights]::ChangePermissions -bor [Security.AccessControl.FileSystemRights]::TakeOwnership
    foreach($r in $acl.GetAccessRules($true,$true,[Security.Principal.SecurityIdentifier])) {
        Rule (-not ($r.AccessControlType -eq [Security.AccessControl.AccessControlType]::Allow -and $r.IdentityReference.Value -notin $trusted -and ($r.FileSystemRights -band $writes) -ne 0)) 'Another principal can write the installation directory.'
    }
    return $full
}
function Regular-File([string]$path,[string]$role='Required file') {
    Rule (-not [string]::IsNullOrWhiteSpace($path)) "$role is not configured."
    Rule ([IO.Path]::IsPathRooted($path) -and [IO.File]::Exists($path)) "$role not found: $path"
    $item=Get-Item -LiteralPath $path
    Rule (-not $item.PSIsContainer -and ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -eq 0) 'Reparse executable denied.'
    return $item.FullName
}
function Check-Tool([string]$path,[string]$pattern,[string]$role='Development tool') {
    $path=Regular-File $path $role
    $result=@(& $path --version)
    Rule ($LASTEXITCODE -eq 0 -and $result.Count -gt 0 -and $result[0] -match $pattern) "$role is incompatible; expected the pinned release."
    Write-Host "Verified $role"
    return $path
}
function Resolve-ConfiguredNode([string]$configured) {
    if (-not [string]::IsNullOrWhiteSpace($configured)) { return $configured }
    # Get-Command may return multiple applications on PATH. Never stringify an
    # array of paths; select exactly the application the current shell prefers.
    $match=Get-Command node.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    Rule ($null -ne $match) 'Node.js 26.12.1 was not found on PATH or in TERN_NODE.'
    return $match.Path
}
# PowerShell 5.1 converts $null passed to a .NET string argument into an
# empty string. File.Replace requires a valid backup path on that runtime.
# The source and destination are same-directory regular files; retain the old
# bytes until the final launcher is verified, and never overwrite a backup.
function Publish-SetupFile([string]$source,[string]$destination,[string]$backup) {
    $source=Regular-File $source 'Staged setup file'
    Rule ([IO.Path]::IsPathRooted($destination) -and [IO.Path]::IsPathRooted($backup)) 'Publication paths must be absolute.'
    Rule ([IO.Path]::GetDirectoryName($source) -eq [IO.Path]::GetDirectoryName($destination) -and [IO.Path]::GetDirectoryName($source) -eq [IO.Path]::GetDirectoryName($backup)) 'Publication must stay in one directory.'
    Rule (-not [IO.File]::Exists($backup) -and -not [IO.Directory]::Exists($backup)) 'Setup backup already exists.'
    if ([IO.File]::Exists($destination)) {
        $destination=Regular-File $destination 'Installed setup file'
        if ((Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash -ceq (Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash) {
            [IO.File]::Delete($source)
            return
        }
        [IO.File]::Replace($source,$destination,$backup)
    } else {
        [IO.File]::Move($source,$destination)
    }
}
function Safe-Member([string]$name) {
    Rule (-not $name.StartsWith('/') -and -not $name.Contains(':') -and -not $name.Contains('\') -and -not ($name.Split('/') -contains '..')) 'Unsafe external archive member.'
}
function Verify-Hash([string]$path,[string]$hash) {
    Rule ((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ieq $hash) 'SHA-256 verification failed.'
}
$stage=Private-Directory $env:TERN_SETUP_STAGE
$root=Private-Directory (Join-Path $env:LOCALAPPDATA 'TernScript')
$versions=Private-Directory (Join-Path $root 'versions')
$toolchains=Private-Directory (Join-Path $root 'toolchains')
$bin=Private-Directory (Join-Path $root 'bin')
Add-Type -AssemblyName System.IO.Compression.FileSystem
$archive=Join-Path $stage 'TernScript.zip'
$productHash=([IO.File]::ReadAllText((Join-Path $stage 'product.sha256'))).Trim()
Rule ($productHash -cmatch '^[a-f0-9]{64}$') 'Embedded package digest is invalid.'
Verify-Hash $archive $productHash
# Distinct, verified packages can share a version during release qualification;
# never delete or replace an already installed package of different contents.
$versions=Private-Directory (Join-Path $versions $productHash)
function Install-ToolArchive([string]$name,[string]$url,[string]$hash,[long]$size,[string]$kind,[string[]]$executables) {
    $final=Join-Path $toolchains $name
    if ([IO.Directory]::Exists($final)) {
        $final=Private-Directory $final
        Rule (([IO.File]::ReadAllText((Join-Path $final '.tern-archive-sha256'))).Trim() -ceq $hash) 'Cached toolchain receipt differs; setup refused to overwrite it.'
        foreach($entry in $executables) {
            $p=Regular-File (Join-Path $final $entry)
            $record=Join-Path $final ('.tern-sha256-'+[IO.Path]::GetFileName($entry))
            Verify-Hash $p (([IO.File]::ReadAllText($record)).Trim())
        }
        Write-Host "Using cached $name"
        return $final
    }
    $temporary=Private-Directory (Join-Path $stage ([Guid]::NewGuid().ToString('N')))
    $archive=Join-Path $temporary ("tool.$kind")
    $expanded=Private-Directory (Join-Path $temporary 'expanded')
    Write-Host ("Downloading {0}: {1:N0} MiB (one time)" -f $name,($size/1MB))
    Invoke-WebRequest -Uri $url -UseBasicParsing -OutFile $archive -TimeoutSec 900
    Rule ((Get-Item -LiteralPath $archive).Length -eq $size) 'Unexpected official archive length.'
    Verify-Hash $archive $hash
    if ($kind -eq 'zip') {
        $zip=[IO.Compression.ZipFile]::OpenRead($archive)
        try { foreach($entry in $zip.Entries) { Safe-Member $entry.FullName } } finally { $zip.Dispose() }
        [IO.Compression.ZipFile]::ExtractToDirectory($archive,$expanded)
    } else {
        $tar=Regular-File (Join-Path $env:SystemRoot 'System32\tar.exe')
        $names=@(& $tar -tzf $archive)
        Rule ($LASTEXITCODE -eq 0) 'WASI archive inspection failed.'
        foreach($entry in $names) { Safe-Member $entry }
        & $tar -xzf $archive -C $expanded
        Rule ($LASTEXITCODE -eq 0) 'WASI archive extraction failed.'
    }
    $candidate=Join-Path $expanded $name
    $candidate=Private-Directory $candidate
    foreach($entry in $executables) {
        $p=Regular-File (Join-Path $candidate $entry)
        [IO.File]::WriteAllText((Join-Path $candidate ('.tern-sha256-'+[IO.Path]::GetFileName($entry))), (Get-FileHash -LiteralPath $p -Algorithm SHA256).Hash.ToLowerInvariant())
    }
    [IO.File]::WriteAllText((Join-Path $candidate '.tern-archive-sha256'),$hash)
    [IO.Directory]::Move($candidate,$final)
    Write-Host "Installed $name"
    return $final
}
# The reuse switch is explicit: trust the already activated tool paths, and
# check exact versions. Default setup only trusts its own SHA-verified cache.
if ($env:TERN_SETUP_REUSE -eq '1') {
    $clang=Check-Tool $env:TERN_CLANG 'clang version 19\.1\.7(?:\s|$)' 'Native LLVM compiler (TERN_CLANG)'
    $wclang=Check-Tool $env:TERN_WASM_CLANG 'clang version (?:19\.1\.7|20\.1\.8)(?:\s|$)' 'Wasm compiler (TERN_WASM_CLANG)'
    $wld=Check-Tool $env:TERN_WASM_LD 'LLD (?:19\.1\.7|20\.1\.8)(?:\s|$)' 'Wasm linker (TERN_WASM_LD)'
    $cv=([string](@(& $wclang --version)[0])) -replace '^.*clang version ([0-9.]+).*$','$1'
    $lv=([string](@(& $wld --version)[0])) -replace '^.*LLD ([0-9.]+).*$','$1'
    Rule ($cv -ceq $lv) 'Wasm compiler and linker versions differ.'
    $nodePath=Resolve-ConfiguredNode $env:TERN_NODE
    $node=Check-Tool $nodePath '^v26\.12\.1$' 'Node.js'
    Write-Host 'Using the explicitly approved existing development tools.'
} else {
    $native=Install-ToolArchive 'llvm-mingw-20250114-msvcrt-x86_64' 'https://github.com/mstorsjo/llvm-mingw/releases/download/20250114/llvm-mingw-20250114-msvcrt-x86_64.zip' 'f63f9657ec5642f456e1788d9083b530d0424dcad7a9a96d92208f2eb98cbf33' 151654593 'zip' @('bin/clang.exe')
    $wasi=Install-ToolArchive 'wasi-sdk-26.0-x86_64-windows' 'https://github.com/WebAssembly/wasi-sdk/releases/download/wasi-sdk-26/wasi-sdk-26.0-x86_64-windows.tar.gz' 'dd624e5bfaefb26cbcedd5334f1fe70f1c588b5b1f3972ae3968e3e12c66a555' 542858794 'tar.gz' @('bin/clang.exe','bin/wasm-ld.exe')
    $clang=Check-Tool (Join-Path $native 'bin/clang.exe') 'clang version 19\.1\.7(?:\s|$)' 'Native LLVM compiler'
    $wclang=Check-Tool (Join-Path $wasi 'bin/clang.exe') 'clang version 20\.1\.8(?:\s|$)' 'Wasm compiler'
    $wld=Check-Tool (Join-Path $wasi 'bin/wasm-ld.exe') 'LLD 20\.1\.8(?:\s|$)' 'Wasm linker'
    $node=$null
    # Reuse only a signed version-matching official Node executable; do not
    # execute an arbitrary program found in the current directory or PATH.
    $existing=Get-Command node.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($existing) {
        try {
            $np=Regular-File $existing.Path 'Existing Node.js'
            $sig=Get-AuthenticodeSignature -LiteralPath $np
            if ($sig.Status -eq 'Valid' -and $null -ne $sig.SignerCertificate -and $sig.SignerCertificate.Subject -match 'CN=(OpenJS Foundation|Node.js Foundation)(,|$)') {
                $node=Check-Tool $np '^v26\.12\.1$' 'Node.js'
                Write-Host 'Using the signed, matching Node.js already installed.'
            }
        } catch { $node=$null }
    }
    if (-not $node) {
        $nodeRoot=Install-ToolArchive 'node-v26.12.1-win-x64' 'https://nodejs.org/dist/v26.12.1/node-v26.12.1-win-x64.zip' 'b3efd5c70cba3308ed46e7e699a9b8aac075bbc6b027fcb39c84c31acc25e2b4' 41901456 'zip' @('node.exe')
        $node=Check-Tool (Join-Path $nodeRoot 'node.exe') '^v26\.12\.1$' 'Node.js'
    }
}
$final=Join-Path $versions '1.0.0-windows-x86_64-backend'
if ([IO.Directory]::Exists($final)) {
    $final=Private-Directory $final
    # Only reuse an installed package byte-for-byte matching this setup.
    $z=[IO.Compression.ZipFile]::OpenRead($archive)
    try {
        foreach($entry in $z.Entries) {
            $p=Regular-File (Join-Path $final $entry.FullName)
            $sha=[Security.Cryptography.SHA256]::Create()
            $stream=$entry.Open()
            try { $h=([BitConverter]::ToString($sha.ComputeHash($stream))).Replace('-','').ToLowerInvariant() }
            finally { $stream.Dispose(); $sha.Dispose() }
            Verify-Hash $p $h
        }
    } finally { $z.Dispose() }
    $cli=Join-Path $final 'ternscript.exe'
} else {
    # The exact offline installer is embedded in the trusted setup executable.
    $installer=[scriptblock]::Create([IO.File]::ReadAllText((Join-Path $stage 'install-windows.ps1')))
    $cli=(& $installer -Archive $archive -Sha256 $productHash -Root $versions | Select-Object -Last 1)
}
$cli=Check-Tool $cli '^ternscript 1\.0\.0$' 'TernScript compiler'
# Verify the new launcher and its exact config before touching the installed
# launcher. The staged executable must have its own config with the fixed name.
$encoding=[Text.UTF8Encoding]::new($false)
$smokeBin=Private-Directory (Join-Path $stage 'launcher-smoke')
$smokeConfig=Join-Path $smokeBin 'ternscript.config'
$launcherPath=Join-Path $smokeBin 'ternscript.exe'
$lines=@("cli=$cli","TERN_CLANG=$clang","TERN_WASM_CLANG=$wclang","TERN_WASM_LD=$wld","TERN_NODE=$node")
foreach($line in $lines) { Rule (-not $line.Contains("`n") -and -not $line.Contains("`r")) 'Invalid tool path.' }
[IO.File]::WriteAllLines($smokeConfig,$lines,$encoding)
[IO.File]::Copy((Join-Path $stage 'launcher.exe'),$launcherPath,$false)
$actual=(& $launcherPath --version | Out-String).Trim()
Rule ($LASTEXITCODE -eq 0 -and $actual -ceq 'ternscript 1.0.0') 'Launcher smoke check failed.'
# Check actual native and browser-target compilation before making PATH active.
$source=Join-Path $stage 'hello.tern'
[IO.File]::WriteAllText($source,'print("Hello, TernScript!")'+[Environment]::NewLine,$encoding)
$nativeSmoke=Join-Path $stage 'hello.exe'
$wasmSmoke=Join-Path $stage 'hello.wasm'
& $launcherPath build $source --profile size -o $nativeSmoke
Rule ($LASTEXITCODE -eq 0) 'Native compiler smoke build failed.'
$output=(& $nativeSmoke | Out-String).Trim()
Rule ($LASTEXITCODE -eq 0 -and $output -ceq 'Hello, TernScript!') 'Native smoke execution failed.'
& $launcherPath build $source --target wasm --profile size -o $wasmSmoke
Rule ($LASTEXITCODE -eq 0) 'WebAssembly smoke build failed.'
$output=(& $node (Join-Path $final 'targets/wasm/run.mjs') $wasmSmoke | Out-String).Trim()
Rule ($LASTEXITCODE -eq 0 -and $output -ceq 'Hello, TernScript!') 'WebAssembly smoke execution failed.'
$project=Join-Path $stage 'smoke-web'
Push-Location $stage
try {
    & $launcherPath new smoke-web --template fullstack
    Rule ($LASTEXITCODE -eq 0 -and [IO.File]::Exists((Join-Path $project 'server.tern')) -and [IO.File]::Exists((Join-Path $project 'ui/main.tern'))) 'Full-stack scaffold smoke failed.'
} finally { Pop-Location }
Write-Host 'Native, WebAssembly and project-creation smoke tests passed.'
# The new launcher has successfully built and run both targets. Publish the
# launcher first (it accepts the existing config format), then the config.
# Atomic same-directory replacement uses unique real backup paths on PS 5.1.
$nonce=[Guid]::NewGuid().ToString('N')
$configNew=Join-Path $bin ("config-$nonce.tmp")
$launcherNew=Join-Path $bin ("launcher-$nonce.tmp")
$configPath=Join-Path $bin 'ternscript.config'
$installedLauncher=Join-Path $bin 'ternscript.exe'
$configBackup=Join-Path $bin ("config-$nonce.bak")
$launcherBackup=Join-Path $bin ("launcher-$nonce.bak")
[IO.File]::Copy($smokeConfig,$configNew,$false)
[IO.File]::Copy($launcherPath,$launcherNew,$false)
Publish-SetupFile $launcherNew $installedLauncher $launcherBackup
Publish-SetupFile $configNew $configPath $configBackup
$actual=(& $installedLauncher --version | Out-String).Trim()
Rule ($LASTEXITCODE -eq 0 -and $actual -ceq 'ternscript 1.0.0') 'Published launcher verification failed; any backups have been retained.'
foreach($backup in @($configBackup,$launcherBackup)) {
    if ([IO.File]::Exists($backup)) { [IO.File]::Delete((Regular-File $backup 'Setup backup')) }
}
Write-Host 'Installed launcher verified.'
$userPath=[Environment]::GetEnvironmentVariable('Path',[EnvironmentVariableTarget]::User)
$parts=@($userPath -split ';' | Where-Object { $_ })
if ($bin -notin $parts) {
    [Environment]::SetEnvironmentVariable('Path',((@($bin)+$parts)-join ';'),[EnvironmentVariableTarget]::User)
}
Write-Host 'TernScript is ready. Open a new terminal (restart VS Code if needed).'
Write-Host 'ternscript new myweb --template fullstack'
Write-Host 'cd myweb'
Write-Host 'ternscript dev .'
