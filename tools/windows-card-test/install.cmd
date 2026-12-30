@echo off
rem Puts the programs beside this file in Windows' Start menu, for the person
rem who runs it. tools/windows-card-test/run types its name into Windows.
set "to=%LOCALAPPDATA%\card-test"
mkdir "%to%" 2> nul
copy /y "%~dp0*.exe" "%to%\"
rem What stands in for a card in CI is a processor, which zink takes only when
rem it is told to.
if "%1" == "software" (
  setx GALLIUM_DRIVER zink
  setx LIBGL_ALWAYS_SOFTWARE 1
)
powershell -NoProfile -NonInteractive -Command "$shell = New-Object -ComObject WScript.Shell; Get-ChildItem $env:to -Filter *.exe | ForEach-Object { $link = $shell.CreateShortcut([Environment]::GetFolderPath('Programs') + '\' + $_.BaseName + '.lnk'); $link.TargetPath = $_.FullName; $link.Save() }"
