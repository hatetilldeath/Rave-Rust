@echo off
setlocal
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
"%CSC%" /nologo /target:winexe /optimize+ /platform:x64 ^
  /out:"%ROOT%\Rave-Rust-Setup.exe" ^
  /win32icon:"%ROOT%\rave.ico" ^
  /resource:"%ROOT%\Rave-Rust.exe",Rave-Rust.exe ^
  /r:System.dll /r:System.Drawing.dll /r:System.Windows.Forms.dll ^
  "%~dp0Setup.cs"
if errorlevel 1 exit /b 1
echo [OK] Built %ROOT%\Rave-Rust-Setup.exe
