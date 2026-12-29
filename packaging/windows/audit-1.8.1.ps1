#Requires -Version 5.1
# Run in a fresh test account, in an x64 Developer PowerShell. See docs/AUDIT-WINDOWS-1.8.1.md.
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT' -or -not [Environment]::Is64BitProcess) {
    throw 'Use 64-bit PowerShell on Windows 10/11.'
}

function Assert-TestProfile {
    foreach ($folder in 'ApplicationData', 'LocalApplicationData') {
        $base = [Environment]::GetFolderPath($folder)
        if (-not $base -or (Test-Path -LiteralPath (Join-Path $base 'skadi-project\nh-rs'))) {
            throw 'Cannot confirm an empty nh-rs profile. Use a fresh Windows test account or VM.'
        }
    }
    if (Get-Process -Name nh-rs -ErrorAction SilentlyContinue) {
        throw 'Close nh-rs before running the audit.'
    }
}

function Invoke-Check([string]$Name, [string[]]$Command, [string]$Program = 'cargo.exe') {
    Write-Host "Running $Name ..."
    $stdout = Join-Path $report "$Name.out.log"
    $stderr = Join-Path $report "$Name.err.log"
    # Arguments here are fixed single tokens. No shell, user input or environment dump.
    $process = Start-Process -FilePath (Get-Command $Program -CommandType Application | Select-Object -First 1).Source `
        -ArgumentList $Command -Wait -NoNewWindow -PassThru `
        -RedirectStandardOutput $stdout -RedirectStandardError $stderr
    $code = $process.ExitCode
    $line = "$Name exit=$code"
    if ($Name -like 'test-*') {
        $result = Select-String -LiteralPath $stdout -Pattern '^test result:'
        $line += ' ' + ($result.Line -join ' ')
        if (-not ($result.Line -match '^test result: ok\. [1-9]\d* passed;') -or
            ($result.Line -notmatch '^test result: ok\. \d+ passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;')) {
            $line += ' CHECK TEST COUNTS'
            $failures.Add($Name)
        }
    }
    if ($Name -like 'duplicates-*' -and (Select-String -LiteralPath $stdout -Pattern '^gpui(_platform)? v')) {
        $line += ' DUPLICATE GPUI'
        $failures.Add($Name)
    }
    if ($Name -match '^(check|clippy|build|test|doc|release)-' -and
        (Select-String -LiteralPath $stderr -Pattern '^warning(\[|:)')) {
        $line += ' COMPILER WARNING'
        $failures.Add($Name)
    }
    Add-Content -LiteralPath $summary -Value $line
    if ($code -ne 0) { $failures.Add($Name) }
    return $code
}

Assert-TestProfile
if ($env:VSCMD_ARG_TGT_ARCH -notin 'x64', 'amd64') { throw 'Open x64 Developer PowerShell for Visual Studio.' }
foreach ($tool in 'link.exe', 'rc.exe', 'fxc.exe', 'rustc.exe', 'cargo.exe', 'git.exe') {
    if (-not (Get-Command $tool -CommandType Application -ErrorAction SilentlyContinue)) {
        throw "Missing $tool. See BUILD.md (Windows)."
    }
}
if (-not ((rustc.exe -Vv) -match '^host: x86_64-pc-windows-msvc$')) {
    throw 'Select stable-x86_64-pc-windows-msvc.'
}
if ($env:RUSTFLAGS -or $env:CARGO_ENCODED_RUSTFLAGS -or $env:CARGO_BUILD_TARGET -or
    $env:GPUI_SHADERS_DIR -or $env:TZ -or (Get-ChildItem Env:CARGO_PROFILE_RELEASE_*)) {
    throw 'Use a clean shell without custom compiler, shader, profile or time zone overrides.'
}

$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$report = Join-Path $root ('target\audit-181\windows-' + [guid]::NewGuid().ToString('N').Substring(0, 10))
$summary = Join-Path $report 'summary.txt'
$failures = New-Object 'System.Collections.Generic.List[string]'
$oldTarget = $env:CARGO_TARGET_DIR
$oldDocFlags = $env:RUSTDOCFLAGS
Push-Location -LiteralPath $root
try {
    $revision = git.exe rev-parse --verify HEAD
    if ($LASTEXITCODE -ne 0) { throw 'Cannot determine Git revision.' }
    $changes = git.exe status --porcelain
    if ($LASTEXITCODE -ne 0 -or $changes) { throw 'Use a clean checkout. Do not discard local changes.' }
    New-Item -ItemType Directory -Path $report | Out-Null
    Write-Host "Report: $report"
    $env:CARGO_TARGET_DIR = Join-Path $report 'build'
    $env:RUSTDOCFLAGS = '-D warnings'
    $date = [DateTimeOffset]::FromUnixTimeSeconds(1653241615).ToLocalTime()
    @("HEAD=$revision", "Windows=$([Environment]::OSVersion.Version)",
      "MSVC=$env:VCToolsVersion", "SDK=$env:WindowsSDKVersion",
      "PowerShell=$($PSVersionTable.PSVersion)", "Zone=$([TimeZoneInfo]::Local.Id)",
      "Mock gallery time=$($date.ToString('yyyy-MM-dd HH:mm:ss (UTCzzz)', [Globalization.CultureInfo]::InvariantCulture))",
      'Manual checks pending: see docs/AUDIT-WINDOWS-1.8.1.md') | Set-Content -LiteralPath $summary -Encoding UTF8
    [void](Invoke-Check 'rustc' @('-Vv') 'rustc.exe')
    [void](Invoke-Check 'cargo' @('-V'))
    [void](Invoke-Check 'fmt' @('fmt', '--all', '--', '--check'))
    foreach ($variant in 'minimum', 'local-web') {
        $flags = @('--locked')
        $deny = @('deny', '--locked')
        if ($variant -eq 'local-web') {
            $flags += @('--features', 'local-web')
            $deny += @('--features', 'local-web')
        }
        [void](Invoke-Check "check-$variant" (@('check') + $flags))
        [void](Invoke-Check "clippy-$variant" (@('clippy', '--all-targets') + $flags + @('--', '-D', 'warnings')))
        [void](Invoke-Check "test-$variant" (@('test') + $flags))
        [void](Invoke-Check "build-$variant" (@('build') + $flags))
        [void](Invoke-Check "doc-$variant" (@('doc', '--no-deps') + $flags))
        [void](Invoke-Check "duplicates-$variant" (@('tree', '-d') + $flags))
        [void](Invoke-Check "deny-$variant" ($deny + @('check')))
        [void](Invoke-Check "deny-msvc-$variant" ($deny + @('--target', 'x86_64-pc-windows-msvc', 'check')))
        $status = Invoke-Check "release-$variant" (@('build', '--release', '--timings') + $flags)
        if ($status -eq 0) {
            $dest = New-Item -ItemType Directory -Path (Join-Path $report $variant)
            $file = Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'release\nh-rs.exe') -Destination $dest.FullName -PassThru
            $hash = (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash
            Add-Content -LiteralPath $summary -Value "$variant bytes=$($file.Length) SHA256=$hash"
        }
    }
    [void](Invoke-Check 'audit-lock' @('audit', '--json'))
    if ($failures.Count) {
        throw "Review these checks in ${report}: $($failures -join ', '). See the Windows audit guide for cargo audit."
    }
    Write-Host 'Automated checks passed. Manual Windows checks are still pending.'
} finally {
    $env:CARGO_TARGET_DIR = $oldTarget
    $env:RUSTDOCFLAGS = $oldDocFlags
    Pop-Location
}
