# Build the Windows x64 release and selected packages in dist/.
param([switch]$Zip, [switch]$Nsis, [switch]$Msi)
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '../..')
try {
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { throw 'Cargo build failed' }
    $Meta = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
    $Version = ($Meta.packages | Where-Object name -eq 'nh-rs').version
    if (-not $Version) { throw 'Cannot read nh-rs version' }
    New-Item -ItemType Directory -Force dist | Out-Null
    $Base = ".\dist\nh-rs-$Version-windows-x64"
    Copy-Item .\target\release\nh-rs.exe "$Base.exe" -Force
    if ($Zip) {
        Compress-Archive -Path .\target\release\nh-rs.exe, .\LICENSE, .\README.md `
            -DestinationPath "$Base.zip" -Force
    }
    if ($Nsis) {
        $MakeNSIS = "${env:ProgramFiles(x86)}\NSIS\makensis.exe"
        if (-not (Test-Path $MakeNSIS)) { $MakeNSIS = (Get-Command makensis.exe).Source }
        & $MakeNSIS "/DAPP_VERSION=$Version" .\packaging\windows\nh-rs.nsis
        if ($LASTEXITCODE -ne 0) { throw 'NSIS build failed' }
    }
    if ($Msi) {
        .\target\wix\wix.exe build .\packaging\windows\nh-rs.wxs -arch x64 `
            -d "AppVersion=$Version" -pdbtype none -o ".\dist\nh-rs-$Version-x64.msi"
        if ($LASTEXITCODE -ne 0) { throw 'WiX build failed' }
    }
    Get-ChildItem .\dist
} finally {
    Pop-Location
}
