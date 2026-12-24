@echo off
cd /d "%~dp0"
if not exist Rave-Rust.exe (echo Build first: build.cmd&pause&exit /b 1)
if "%~1"=="" (start "" "%~dp0Rave-Rust.exe"&exit /b 0)
"%~dp0Rave-Rust.exe" %*
exit /b %errorlevel%
