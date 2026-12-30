# install.bat starts the app server as itself (windows-guest-install.nix):
# a cmd or powershell around it would show a console on the guest, which
# the host would then stream. The server is a Windows-subsystem program.
{ pkgs }:

let
  install = import ../pkgs/windows-guest-install.nix {
    inherit (pkgs) writeText;
    guestPort = "7180";
  };
in
pkgs.runCommand "losos-windows-guest-install"
  {
    inherit install;
    main = ../../src/app-windows/windows-server/src/main.rs;
  }
  ''
    grep -F 'windows_subsystem = "windows"' "$main"
    grep -F 'schtasks /create /f /tn "LosOS App Server"' "$install"
    grep -F '/tr "\"%DIR%\windows-app-server.exe\""' "$install"
    ! grep -E 'LosOS App Server".*(cmd\.exe|powershell\.exe)' "$install"
    grep -F 'WindowStyle Hidden' "$install"
    touch $out
  ''
