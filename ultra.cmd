@echo off
rem Runs Ultra Maker from the repository. Build once first: cargo build --release
if exist "%~dp0target\release\ultra.exe" ("%~dp0target\release\ultra.exe" --root "%~dp0." %* & exit /b)
if exist "%~dp0target\debug\ultra.exe" ("%~dp0target\debug\ultra.exe" --root "%~dp0." %* & exit /b)
echo Ultra Maker is not built yet. Run: cargo build --release 1>&2
exit /b 1
