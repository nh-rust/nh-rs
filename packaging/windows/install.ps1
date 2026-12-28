# Download and launch the selected nh-rs Windows installer.
param([switch]$Minimum, [Alias('local-web')][switch]$LocalWeb)
$ErrorActionPreference = 'Stop'

$Russian = (Get-UICulture).TwoLetterISOLanguageName -eq 'ru'
function Write-Localized($English, $RussianText) {
    if ($Russian) { $RussianText } else { $English }
}

if ($Minimum -and $LocalWeb) {
    throw (Write-Localized 'Pass either -Minimum or -LocalWeb.' 'Укажите только -Minimum или -LocalWeb.')
}

$Name = 'nh-rs-local-web'
if ($Minimum) {
    $Name = 'nh-rs'
} elseif (-not $LocalWeb) {
    Write-Localized 'nh-rs edition:' 'Вариант установки nh-rs:'
    Write-Localized '  1) Without local-web' '  1) Без local-web'
    Write-Localized '  2) With local-web (default)' '  2) С local-web (по умолчанию)'
    $Prompt = Write-Localized 'Choose edition [2]' 'Выберите вариант [2]'
    do {
        $Choice = (Read-Host $Prompt).Trim()
    } until ($Choice -in @('1', '2', ''))
    if ($Choice -eq '1') { $Name = 'nh-rs' }
}

Write-Localized 'Windows installer format:' 'Формат установщика Windows:'
Write-Localized '  1) NSIS (current user)' '  1) NSIS (для текущего пользователя)'
Write-Localized '  2) MSI (all users)' '  2) MSI (для всех пользователей)'
$Prompt = Write-Localized 'Choose format [1/2]' 'Выберите формат [1/2]'
do {
    $Choice = (Read-Host $Prompt).Trim()
} until ($Choice -in @('1', '2'))

$Repo = if ($env:NH_RS_REPO) { $env:NH_RS_REPO } else { 'nh-rust/nh-rs' }
$Release = Invoke-RestMethod -UseBasicParsing "https://api.github.com/repos/$Repo/releases/latest"
$Version = $Release.tag_name -creplace '^v', ''
$FileName = if ($Choice -eq '1') { "$Name-$Version-setup-x64.exe" } else { "$Name-$Version-x64.msi" }
$Asset = $Release.assets | Where-Object { $_.name -ceq $FileName } | Select-Object -First 1
if (-not $Asset) {
    throw (Write-Localized "The latest release does not contain $FileName." "В последнем релизе нет файла $FileName.")
}

$TempDir = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
New-Item -ItemType Directory $TempDir | Out-Null
try {
    $File = Join-Path $TempDir $FileName
    Invoke-WebRequest -UseBasicParsing $Asset.browser_download_url -OutFile $File
    if ($Choice -eq '1') {
        $Result = Start-Process -FilePath $File -Wait -PassThru
        $AcceptedExitCodes = @(0, 1) # Installed or canceled.
    } else {
        $Result = Start-Process -FilePath "$env:SystemRoot\System32\msiexec.exe" -ArgumentList "/i `"$File`"" -Wait -PassThru
        $AcceptedExitCodes = @(0, 1602, 1641, 3010) # Installed, canceled, or reboot required/initiated.
    }
    if ($Result.ExitCode -notin $AcceptedExitCodes) {
        throw (Write-Localized "Installer exited with code $($Result.ExitCode)." "Установщик завершился с кодом $($Result.ExitCode).")
    }
} finally {
    Remove-Item -LiteralPath $TempDir -Recurse -Force
}
