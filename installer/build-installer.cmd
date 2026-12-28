@echo off
setlocal enabledelayedexpansion
set "ROOT=%~dp0.."
set "CSC=%WINDIR%\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
if not exist "%CSC%" (
  echo [ERROR] csc.exe not found at %CSC%
  exit /b 1
)
if not exist "%ROOT%\Rave-Rust.exe" (
  echo [ERROR] Rave-Rust.exe not found. Run build.cmd first.
  exit /b 1
)
if not exist "%ROOT%\rave.ico" (
  echo [ERROR] rave.ico not found.
  exit /b 1
)

set "APP_VER=0.71.0"
for /f "usebackq tokens=1,2 delims==" %%A in ("%ROOT%\Cargo.toml") do (
  set "K=%%~A"
  if "!K: =!"=="version" (
    set "V=%%~B"
    set "V=!V: =!"
    set "V=!V:"=!"
    if not "!V!"=="" set "APP_VER=!V!"
    goto :got_ver
  )
)
:got_ver

set "VER_CS=%TEMP%\RaveRustVersionInfo_%RANDOM%.cs"
> "%VER_CS%" echo using System.Reflection;
>> "%VER_CS%" echo [assembly: AssemblyTitle("Rave-Rust Setup")]
>> "%VER_CS%" echo [assembly: AssemblyProduct("Rave-Rust")]
>> "%VER_CS%" echo [assembly: AssemblyDescription("Rave-Rust Desktop Client Installer")]
>> "%VER_CS%" echo [assembly: AssemblyVersion("%APP_VER%.0")]
>> "%VER_CS%" echo [assembly: AssemblyFileVersion("%APP_VER%.0")]
>> "%VER_CS%" echo static class BuildMeta { internal const string Version = "%APP_VER%"; }

"%CSC%" /nologo /target:winexe /optimize+ /platform:x64 /codepage:65001 ^
  /out:"%ROOT%\Rave-Rust-Setup.exe" ^
  /win32icon:"%ROOT%\rave.ico" ^
  /resource:"%ROOT%\Rave-Rust.exe",Rave-Rust.exe ^
  /r:System.dll /r:System.Core.dll /r:System.Drawing.dll /r:System.Windows.Forms.dll ^
  "%VER_CS%" "%~dp0Setup.cs"
set "RC=%ERRORLEVEL%"
del /q "%VER_CS%" >nul 2>&1
if not "%RC%"=="0" exit /b %RC%
echo [OK] Built %ROOT%\Rave-Rust-Setup.exe (v%APP_VER%)
