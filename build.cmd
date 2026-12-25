@echo off
setlocal
cd /d "%~dp0"
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if not exist "%VSWHERE%" (echo Install MSVC Build Tools with Desktop C++ and Windows SDK.&exit /b 1)
for /f "usebackq delims=" %%i in (`"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "VS=%%i"
if not defined VS (echo MSVC Build Tools were not found.&exit /b 1)
call "%VS%\VC\Auxiliary\Build\vcvars64.bat" >nul || exit /b 1
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
cl /nologo /MD /O2 /EHsc /utf-8 /std:c++17 /c native.cpp /Fonative.obj || exit /b 1
cl /nologo /MD /O2 /EHsc /utf-8 /std:c++17 /c media.cpp /Fomedia.obj || exit /b 1
cl /nologo /MD /O2 /EHsc /utf-8 /std:c++17 /c identity.cpp /Foidentity.obj || exit /b 1
cl /nologo /MD /O2 /EHsc /utf-8 /std:c++17 /c lan.cpp /Folan.obj || exit /b 1
cl /nologo /MD /O2 /EHsc /utf-8 /std:c++17 /c http_win.cpp /Fohttp_win.obj || exit /b 1
lib /nologo /OUT:adapter.lib native.obj media.obj identity.obj lan.obj http_win.obj || exit /b 1
cargo build --release --offline || exit /b 1
cargo test --release --offline || exit /b 1
copy /Y "target\release\Rave-Rust.exe" "Rave-Rust.exe" >nul || exit /b 1
