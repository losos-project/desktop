# The folder that dockur copies to C:\OEM, less this PC's token
# (windows-app-support-setup.nix): the installer
# (windows-guest-install.nix), the app server, and what draws with the PC's
# card (windows-card/guest.nix). A new image brings another one when any of
# it changed.
{
  runCommand,
  writeText,
  windows-app-server,
  windows-card-guest,
  guestPort,
}:

let
  install = import ./windows-guest-install.nix { inherit writeText guestPort; };
in
runCommand "windows-guest-files" { passthru = { inherit install; }; } ''
  mkdir $out
  cp ${install.install} $out/install.bat
  cp ${install.installQuiet} $out/install-quiet.bat
  cp ${../../src/app-windows/windows-server/oem/win7games.ps1} $out/win7games.ps1
  cp ${../../src/app-windows/windows-server/oem/slim-apps.ps1} $out/slim-apps.ps1
  cp ${../../src/app-windows/windows-server/oem/slim.ps1} $out/slim.ps1
  # The exe and the mingw runtime DLLs it loads from its own folder (symlinks
  # in the store, so followed).
  cp -L ${windows-app-server}/bin/*.exe ${windows-app-server}/bin/*.dll $out/
  cp -rL ${windows-card-guest} $out/card
''
