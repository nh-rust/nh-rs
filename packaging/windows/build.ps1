# Build the Windows x64 release and selected packages in dist/.
param([switch]$Zip, [switch]$Nsis, [switch]$Msi)
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '../..')
try {
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { throw 'Cargo build failed' }
    $MetaJson = cargo metadata --locked --no-deps --format-version 1
    if ($LASTEXITCODE -ne 0) { throw 'Cannot read Cargo metadata' }
    $Meta = $MetaJson | ConvertFrom-Json
    $Version = ($Meta.packages | Where-Object name -eq 'nh-rs').version
    if (-not $Version) { throw 'Cannot read nh-rs version' }
    New-Item -ItemType Directory -Force dist | Out-Null
    $Base = ".\dist\nh-rs-$Version-windows-x64"
    Copy-Item .\target\release\nh-rs.exe "$Base.exe" -Force
    if ($Zip) {
        $Stage = Join-Path (Resolve-Path .\dist) ([guid]::NewGuid().ToString())
        New-Item -ItemType Directory $Stage | Out-Null
        try {
            Copy-Item .\target\release\nh-rs.exe, .\LICENSE, .\README.md $Stage
            [IO.File]::WriteAllText((Join-Path $Stage 'nh-rs-portable.txt'), "nh-rs portable v1`n")
            Compress-Archive -Path "$Stage\*" -DestinationPath "$Base.zip" -Force
        } finally {
            Remove-Item -LiteralPath $Stage -Recurse -Force
        }
    }
    if ($Nsis) {
        $MakeNSIS = "${env:ProgramFiles(x86)}\NSIS\makensis.exe"
        if (-not (Test-Path $MakeNSIS)) {
            $MakeNSISCommand = Get-Command makensis.exe -ErrorAction SilentlyContinue
            if ($null -eq $MakeNSISCommand) { throw 'NSIS makensis.exe was not found. Install NSIS 3 first.' }
            $MakeNSIS = $MakeNSISCommand.Source
        }
        & $MakeNSIS "/DAPP_VERSION=$Version" .\packaging\windows\nh-rs.nsis
        if ($LASTEXITCODE -ne 0) { throw 'NSIS build failed' }
    }
    if ($Msi) {
        $Wix = '.\target\wix\wix.exe'
        if (-not (Test-Path $Wix)) { throw 'Install WiX Toolset 5.0.2 first. See BUILD.md (MSI).' }
        $UI = 'WixToolset.UI.wixext/5.0.2'
        # WiX returns 2 when no matching extension is cached.
        & $Wix extension list -g $UI
        if ($LASTEXITCODE -eq 2) {
            & $Wix extension add -g $UI
            if ($LASTEXITCODE -ne 0) { throw 'Cannot install WiX UI extension' }
        } elseif ($LASTEXITCODE -ne 0) {
            throw 'Cannot list WiX extensions'
        }
        # WixUI expects RTF. Keep the displayed license in sync with LICENSE.
        New-Item -ItemType Directory -Force .\target\wix | Out-Null
        $License = (Get-Content -Raw .\LICENSE).Replace('\', '\\').Replace('{', '\{').Replace('}', '\}')
        $Rtf = '{\rtf1\ansi ' + ($License -replace '\r?\n', '\par ') + '}'
        Set-Content .\target\wix\license.rtf $Rtf -Encoding Ascii
        & $Wix build .\packaging\windows\nh-rs.wxs -arch x64 -ext $UI -culture ru-RU `
            -d "AppVersion=$Version" -pdbtype none -o ".\dist\nh-rs-$Version-x64.msi"
        if ($LASTEXITCODE -ne 0) { throw 'WiX build failed' }
    }
    Get-ChildItem .\dist
} finally {
    Pop-Location
}
