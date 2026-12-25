@echo off
setlocal

rem Load the MSVC x64 environment so cargo can find link.exe, rc.exe, etc.
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if not exist "%VSWHERE%" (
    echo ERROR: Visual Studio Installer's vswhere.exe was not found.
    echo Install Visual Studio 2022 or Build Tools 2022 with "Desktop development with C++".
    exit /b 1
)

rem There may be multiple Visual Studio instances. Select one that actually
rem contains the MSVC x64/x86 tools instead of blindly selecting the newest one.
set "VSINSTALL="
for /f "usebackq tokens=*" %%i in (`"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "VSINSTALL=%%i"
if not defined VSINSTALL (
    echo ERROR: Visual Studio or Build Tools installation was not found.
    echo Install Visual Studio 2022 or Build Tools 2022 with the MSVC x64 tools and Windows SDK.
    exit /b 1
)

set "VSDEVCMD=%VSINSTALL%\Common7\Tools\VsDevCmd.bat"
if not exist "%VSDEVCMD%" (
    echo ERROR: VsDevCmd.bat was not found at "%VSDEVCMD%".
    echo Repair the Visual Studio installation and include "Desktop development with C++".
    exit /b 1
)

call "%VSDEVCMD%" -no_logo -arch=amd64 -host_arch=amd64
if errorlevel 1 (
    echo ERROR: Could not initialize the Visual Studio x64 build environment.
    exit /b 1
)

where link.exe >nul 2>&1
if errorlevel 1 (
    echo ERROR: link.exe is still unavailable after initializing Visual Studio.
    echo In Visual Studio Installer, add MSVC v143 x64/x86 build tools and a Windows 10 or 11 SDK.
    exit /b 1
)

where cargo >nul 2>&1
if errorlevel 1 (
    echo ERROR: cargo was not found. Install Rust stable with the x86_64-pc-windows-msvc toolchain.
    exit /b 1
)

echo Building nh-rs with the Visual Studio x64 environment...
powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0build.ps1" %*
exit /b %errorlevel%
