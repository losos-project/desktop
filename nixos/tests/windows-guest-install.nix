# The app server is a Windows-subsystem program, and nothing opens a console
# window around it or beside it: install.bat only puts it in place, and the
# server runs the rest with no window (windows-guest-install.nix).
{ pkgs }:

let
  guest = import ../pkgs/windows-guest-install.nix {
    inherit (pkgs) writeText;
    guestPort = "7180";
  };
in
pkgs.runCommand "losos-windows-guest-install"
  {
    inherit (guest) install installQuiet;
    main = ../../src/app-windows/windows-server/src/main.rs;
  }
  ''
    grep -F 'windows_subsystem = "windows"' "$main"
    grep -F 'windows-app-server.exe" quiet "%~dp0install-quiet.bat"' "$install"
    grep -F 'schtasks /create /f /tn "LosOS App Server"' "$installQuiet"
    grep -F '/tr "\"%DIR%\windows-app-server.exe\""' "$installQuiet"
    # Each task starts the server, never cmd.exe or powershell.exe itself.
    test "$(grep -c '/create' "$installQuiet")" = \
      "$(grep -cF '/tr "\"%DIR%\windows-app-server.exe\"' "$installQuiet")"
    # Every line ends as Windows' do.
    ! grep -v $'\r$' "$install" "$installQuiet"
    touch $out
  ''
