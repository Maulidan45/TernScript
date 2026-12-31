# Actual Windows x64 runtime gate. No WSL. No automatic downloads.
[CmdletBinding()]
param([Parameter(Mandatory=$true)][string]$Compiler,
      [string]$SourceRoot = (Join-Path $PSScriptRoot ".."),
      [string]$Clang,
      [string]$MemoryRuntime,
      [string]$WasmClang,
      [string]$WasmLd,
      [string]$ExpectedVersion,
      [switch]$CheckOnly)
$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { throw 'This test must run on actual Windows.' }
if ([Environment]::Is64BitOperatingSystem -ne $true) { throw 'Windows x64 required.' }
if (Test-Path Variable:PSNativeCommandUseErrorActionPreference) {
    $PSNativeCommandUseErrorActionPreference = $false
}
$Compiler = (Resolve-Path $Compiler).Path
$SourceRoot = (Resolve-Path $SourceRoot).Path
$Work = Join-Path ([IO.Path]::GetTempPath()) ('tern-windows-test-' + [Guid]::NewGuid().ToString('N'))
[void](New-Item -ItemType Directory -Path $Work)
$checks=0
function Expect([bool]$Condition,[string]$Name) {
    if (-not $Condition) { throw "FAIL: $Name" }
    $script:checks++
}
function Invoke-Checked([string]$Program,[string[]]$Arguments,[int]$Exit=0) {
    # Capture stdout/stderr independently, preserve actual exit status.
    $id=[Guid]::NewGuid().ToString('N')
    $stderr=Join-Path $Work "$id.err"
    $stdout= & $Program @Arguments 2> $stderr
    $status=$LASTEXITCODE
    $err=if(Test-Path $stderr){Get-Content $stderr -Raw}else{''}
    if ($status -ne $Exit) { throw "Unexpected exit $status (expected $Exit): $Program $($Arguments -join ' ') $err" }
    return (($stdout | Out-String).Trim())
}
$hadClang = Test-Path Env:TERN_CLANG
$oldClang = $env:TERN_CLANG
$hadMemory = Test-Path Env:TERN_WIN_CORE_LIB
$oldMemory = $env:TERN_WIN_CORE_LIB
$hadArgs = Test-Path Env:TERN_ALLOW_ARGS
$oldArgs = $env:TERN_ALLOW_ARGS
$hadStdin = Test-Path Env:TERN_ALLOW_STDIN
$oldStdin = $env:TERN_ALLOW_STDIN
$hadWasmClang = Test-Path Env:TERN_WASM_CLANG
$oldWasmClang = $env:TERN_WASM_CLANG
$hadWasmLd = Test-Path Env:TERN_WASM_LD
$oldWasmLd = $env:TERN_WASM_LD
try {
    if (-not $ExpectedVersion) {
        $manifest = Join-Path $SourceRoot 'tools/cli/Cargo.toml'
        if (Test-Path -LiteralPath $manifest) {
            $m = [regex]::Match([IO.File]::ReadAllText($manifest), '(?m)^version\s*=\s*"([^"]+)"')
            if ($m.Success) { $ExpectedVersion = $m.Groups[1].Value }
        }
        if (-not $ExpectedVersion) {
            throw 'Pass -ExpectedVersion with the exact version printed by the distributed compiler.'
        }
    }
    Expect ((Invoke-Checked $Compiler @('--version')) -eq "ternscript $ExpectedVersion") 'version'
    $cases=@(
        @('examples/hello.tern',"Hello, World!"),
        @('examples/calculator.tern',"Answer: 30`n120"),
        @('examples/control.tern',"Hello, Dana`n3`n10"),
        @('examples/module_project/main.tern',"12`n10`n5`n2"),
        @('tests/language/arithmetic.tern',''),
        @('tests/language/nested.tern',"42`n99`n3`n8"),
        @('tests/language/ownership.tern',''),
        @('tests/language/variants.tern','')
    )
    if($MemoryRuntime) {
        $env:TERN_WIN_CORE_LIB=(Resolve-Path $MemoryRuntime).Path
        $cases += ,@('examples/text/main.tern',"TernScript — Halo, dunia 🌊`n31`n26")
        $cases += ,@('examples/collections_dynamic/main.tern',"42`n100`n11")
        $cases += ,@('examples/collections_typed/main.tern',"5.5`ntrue`nNo price")
        $cases += ,@('tests/language/text.tern','')
        $cases += ,@('examples/windows_memory_json/main.tern',"Dana`n42`ntrue`n2")
        $cases += ,@('examples/context_tasks/main.tern',"60`n0")
        $cases += ,@('examples/windows_task_text/main.tern',"7`n0`nAfter task")
    }
    foreach($case in $cases) {
        $src=Join-Path $SourceRoot $case[0]
        Expect ((Invoke-Checked $Compiler @('check',$src)) -eq 'Check passed') "check $($case[0])"
        $ir=Invoke-Checked $Compiler @('ir',$src)
        Expect ($ir.Contains('declare i32 @_write(i32, ptr, i32)') -and -not $ir.Contains('declare i64 @write')) "Windows CRT ABI $($case[0])"
    }
    $bad=Join-Path $Work 'invalid.tern'
    Set-Content -Encoding ASCII $bad 'print(unknown_variable)'
    [void](Invoke-Checked $Compiler @('check',$bad) 1)
    Expect $true 'invalid source denied'
    $deny=Join-Path $SourceRoot 'examples/file_processing/main.tern'
    [void](Invoke-Checked $Compiler @('check',$deny) 1)
    Expect $true 'unported filesystem runtime denied'
    $store=Join-Path $SourceRoot 'examples/todo/server.tern'
    [void](Invoke-Checked $Compiler @('check',$store) 0)
    Expect $true 'manifest-checked durable store frontend accepted'
    if($CheckOnly) {
        Write-Output "PASS $checks actual Windows core frontend checks (build not tested)."
        exit 0
    }
    if(-not $Clang){throw 'Pass -Clang with the verified LLVM-mingw 19.1.7 clang.exe, or -CheckOnly.'}
    $env:TERN_CLANG=(Resolve-Path $Clang).Path
    $caseIndex=0
    foreach($case in $cases) {
        $caseIndex++
        $src=Join-Path $SourceRoot $case[0]
        $expected=$case[1]
        $exe=Join-Path $Work ('app-'+$caseIndex+' space.exe')
        [void](Invoke-Checked $Compiler @('build',$src,'--profile','size','-o',$exe))
        $m=[IO.File]::ReadAllBytes($exe)
        Expect ($m[0] -eq 77 -and $m[1] -eq 90) "PE magic $($case[0])"
        $actual=(Invoke-Checked $exe @()) -replace "`r`n","`n"
        Expect ($actual -ceq $expected) "native executable $($case[0])"
        $actual=(Invoke-Checked $Compiler @('run',$src,'--profile','size')) -replace "`r`n","`n"
        Expect ($actual -ceq $expected) "run $($case[0])"
        $hash=(Get-FileHash $exe -Algorithm SHA256).Hash
        [void](Invoke-Checked $Compiler @('build',$src,'--profile','size','-o',$exe) 1)
        Expect ((Get-FileHash $exe -Algorithm SHA256).Hash -eq $hash) 'existing output unchanged'
    }
    if($MemoryRuntime) {
        # Explicit grants and actual Unicode arguments through the Windows wide argv.
        $argsExe=Join-Path $Work 'args.exe'
        [void](Invoke-Checked $Compiler @('build',(Join-Path $SourceRoot 'examples/cli/main.tern'),'-o',$argsExe))
        Remove-Item Env:TERN_ALLOW_ARGS -ErrorAction SilentlyContinue
        [void](Invoke-Checked $argsExe @('Tern') 77)
        $env:TERN_ALLOW_ARGS='1'
        $out=(Invoke-Checked $argsExe @('Halo Tern','🌊','--literal')) -replace "`r`n","`n"
        Expect ($out -ceq "Halo TernScript`n🌊`n--literal") 'actual Windows Unicode arguments'
        [void](Invoke-Checked $argsExe (@('x') * 65) 77)
        Expect $true 'too many arguments denied'
        $stdinExe=Join-Path $Work 'stdin.exe'
        [void](Invoke-Checked $Compiler @('build',(Join-Path $SourceRoot 'examples/cli/stdin/main.tern'),'-o',$stdinExe))
        $inputFile=Join-Path $Work 'stdin.bin'
        $stdoutFile=Join-Path $Work 'stdin.out'
        $stderrFile=Join-Path $Work 'stdin.err'
        [IO.File]::WriteAllBytes($inputFile,[Text.Encoding]::UTF8.GetBytes('Halo Tern 🌊'))
        Remove-Item Env:TERN_ALLOW_STDIN -ErrorAction SilentlyContinue
        $p=Start-Process -FilePath $stdinExe -RedirectStandardInput $inputFile -RedirectStandardOutput $stdoutFile -RedirectStandardError $stderrFile -NoNewWindow -Wait -PassThru
        Expect ($p.ExitCode -eq 77) 'stdin denied without grant'
        $env:TERN_ALLOW_STDIN='1'
        $p=Start-Process -FilePath $stdinExe -RedirectStandardInput $inputFile -RedirectStandardOutput $stdoutFile -RedirectStandardError $stderrFile -NoNewWindow -Wait -PassThru
        $out=[IO.File]::ReadAllText($stdoutFile,[Text.Encoding]::UTF8).Trim() -replace "`r`n","`n"
        Expect ($p.ExitCode -eq 0 -and $out -ceq "14`n11`nHalo TernScript 🌊") 'bounded UTF8 stdin'
        [IO.File]::WriteAllBytes($inputFile,[byte[]]@(255))
        $p=Start-Process -FilePath $stdinExe -RedirectStandardInput $inputFile -RedirectStandardOutput $stdoutFile -RedirectStandardError $stderrFile -NoNewWindow -Wait -PassThru
        Expect ($p.ExitCode -eq 77) 'invalid UTF8 stdin denied'
    }
    if($MemoryRuntime) {
        $unicodeSrc=Join-Path $SourceRoot 'examples/windows_unicode/main.tern'
        $unicodeExe=Join-Path $Work 'unicode.exe'
        [void](Invoke-Checked $Compiler @('build',$unicodeSrc,'-o',$unicodeExe))
        $unicodeOut=Join-Path $Work 'unicode.out'
        $unicodeErr=Join-Path $Work 'unicode.err'
        $process=Start-Process -FilePath $unicodeExe -RedirectStandardOutput $unicodeOut -RedirectStandardError $unicodeErr -Wait -PassThru -NoNewWindow
        $utf8=[System.Text.UTF8Encoding]::new($false,$true)
        $actual=$utf8.GetString([IO.File]::ReadAllBytes($unicodeOut)) -replace "`r`n","`n"
        $expected="Indonesia — é 中文 العربية 日本語 🌊`nUnicode 42: café — 🌊`nText — café 中文 العربية 🌊`n42`nÉka 🌊`n"
        Expect ($process.ExitCode -eq 0 -and $actual -ceq $expected) 'exact redirected mixed Unicode UTF-8 and output order'
    }
    $failure=Join-Path $Work 'overflow.tern'
    Set-Content -Encoding ASCII $failure 'let n = 9223372036854775807'
    Add-Content -Encoding ASCII $failure 'print(n + 1)'
    [void](Invoke-Checked $Compiler @('run',$failure) 70)
    Expect $true 'checked arithmetic exit 70'
    $failure=Join-Path $Work 'assert.tern'
    Set-Content -Encoding ASCII $failure 'assert(false)'
    [void](Invoke-Checked $Compiler @('run',$failure) 73)
    Expect $true 'assertion exit 73'
    $wasm=Join-Path $Work 'hello.wasm'
    $wasmArgs=@('build',(Join-Path $SourceRoot 'examples/hello.tern'),'--target','wasm','-o',$wasm)
    if($WasmClang -and $WasmLd) {
        $env:TERN_WASM_CLANG=(Resolve-Path $WasmClang).Path
        $env:TERN_WASM_LD=(Resolve-Path $WasmLd).Path
        [void](Invoke-Checked $Compiler $wasmArgs)
        $m=[IO.File]::ReadAllBytes($wasm)
        Expect ($m[0] -eq 0 -and $m[1] -eq 97 -and $m[2] -eq 115 -and $m[3] -eq 109) 'Wasm emitted from Windows'
    } else {
        Remove-Item Env:TERN_WASM_CLANG -ErrorAction SilentlyContinue
        [void](Invoke-Checked $Compiler $wasmArgs 1)
        Expect (-not (Test-Path $wasm)) 'missing separate full LLVM Wasm toolchain denied'
        Write-Output 'Windows Wasm emission not tested (requires separate full LLVM 19.1.7).'
    }
    $env:TERN_CLANG=$Compiler
    [void](Invoke-Checked $Compiler @('build',(Join-Path $SourceRoot 'examples/hello.tern'),'-o',(Join-Path $Work 'wrong.exe')) 1)
    Expect (-not (Test-Path (Join-Path $Work 'wrong.exe'))) 'unverified toolchain denied'
    Write-Output "PASS $checks actual Windows frontend, native executable, failure-safety and toolchain checks."
}
finally {
    if($hadClang){$env:TERN_CLANG=$oldClang}else{Remove-Item Env:TERN_CLANG -ErrorAction SilentlyContinue}
    if($hadWasmClang){$env:TERN_WASM_CLANG=$oldWasmClang}else{Remove-Item Env:TERN_WASM_CLANG -ErrorAction SilentlyContinue}
    if($hadWasmLd){$env:TERN_WASM_LD=$oldWasmLd}else{Remove-Item Env:TERN_WASM_LD -ErrorAction SilentlyContinue}
    if($hadMemory){$env:TERN_WIN_CORE_LIB=$oldMemory}else{Remove-Item Env:TERN_WIN_CORE_LIB -ErrorAction SilentlyContinue}
    if($hadArgs){$env:TERN_ALLOW_ARGS=$oldArgs}else{Remove-Item Env:TERN_ALLOW_ARGS -ErrorAction SilentlyContinue}
    if($hadStdin){$env:TERN_ALLOW_STDIN=$oldStdin}else{Remove-Item Env:TERN_ALLOW_STDIN -ErrorAction SilentlyContinue}
    Remove-Item -LiteralPath $Work -Recurse -Force
}
# A successful negative test may leave LASTEXITCODE nonzero.
# Reach success only after every assertion and cleanup completed.
exit 0
