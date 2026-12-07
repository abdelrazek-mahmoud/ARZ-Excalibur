@echo off
cd /d "%~dp0"
echo Installing ARZ-Excalibur into Adobe Premiere (No Windows background startup)...
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0install-premiere-bridge.ps1"
echo.
echo Done! Open Adobe Premiere and go to Window ^> Extensions ^> ARZ Excalibur (or press Alt+Space).
pause
