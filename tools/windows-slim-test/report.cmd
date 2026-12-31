@echo off
rem What a slim Windows is made of, for tools/windows-slim-test/run.
set "OUT=%~dp0"
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0report.ps1" > "%OUT%report.new" 2>&1
copy /y "%ProgramData%\LosOS App Server\slim.log" "%OUT%slim.txt" >nul
move /y "%OUT%report.new" "%OUT%report.txt"
