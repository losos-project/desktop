# What dockur runs in Windows at the first sign-in, from C:\OEM: puts the
# server and its token in ProgramData, opens its port to the virtual
# network, and starts it at every sign-in of this account, with the
# highest rights the account has, which windows of programs run as
# administrator need to be driven. Run again, it replaces what it
# installed: the server is renewed with the image.
#
# It also has win7games.ps1 (docs/windows-apps.md#the-classic-games) run at
# every sign-in until the classic Windows 7 games are in. That is a task of
# its own, so a download that fails never stops the server from starting.
{ writeText, guestPort }:

writeText "install.bat" ''
  @echo off
  rem Installs LosOS's app server in this Windows (docs/windows-apps.md).
  set "DIR=%ProgramData%\LosOS App Server"
  mkdir "%DIR%" 2>nul
  schtasks /end /tn "LosOS App Server" >nul 2>&1
  taskkill /f /im windows-app-server.exe >nul 2>&1
  copy /y "%~dp0windows-app-server.exe" "%DIR%\windows-app-server.exe"
  copy /y "%~dp0*.dll" "%DIR%\"
  copy /y "%~dp0token" "%DIR%\token"
  icacls "%DIR%\token" /inheritance:r /grant:r "*S-1-5-18:F" "*S-1-5-32-544:R"
  netsh advfirewall firewall delete rule name="LosOS App Server" >nul 2>&1
  netsh advfirewall firewall add rule name="LosOS App Server" dir=in action=allow protocol=TCP localport=${guestPort}
  rem The server is a Windows-subsystem program: started as itself, it has no
  rem console. cmd.exe or powershell.exe around it would show one.
  schtasks /create /f /tn "LosOS App Server" /sc onlogon /rl highest /tr "\"%DIR%\windows-app-server.exe\""
  schtasks /run /tn "LosOS App Server"
  copy /y "%~dp0win7games.ps1" "%DIR%\win7games.ps1"
  schtasks /create /f /tn "LosOS Windows 7 Games" /sc onlogon /rl highest /tr "powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File \"%DIR%\win7games.ps1\""
  schtasks /run /tn "LosOS Windows 7 Games"
''
