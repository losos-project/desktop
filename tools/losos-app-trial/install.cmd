@echo off
rem Puts LosOS.exe beside this file in Windows' Start menu, for the person who
rem runs it. tools/losos-app-trial/windows types its name into Windows.
set "to=%LOCALAPPDATA%\losos-app"
mkdir "%to%" 2> nul
copy /y "%~dp0LosOS.exe" "%to%\"
powershell -NoProfile -NonInteractive -Command "$shell = New-Object -ComObject WScript.Shell; $link = $shell.CreateShortcut([Environment]::GetFolderPath('Programs') + '\LosOS.lnk'); $link.TargetPath = $env:to + '\LosOS.exe'; $link.Save(); Get-ItemProperty 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\*' | Select-Object name, pv | Out-File -Encoding utf8 '%~dp0webview.txt'"
