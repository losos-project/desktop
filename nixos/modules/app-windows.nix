# app-windows on every target (docs/app-windows.md): the client that shows
# a guest system's apps in the app grid and its windows as windows here.
# A guest's own module starts it, with that guest's server and token:
# macos-apps.nix, for macOS in a container on a Mac.
#
# What it does without a window: Mac packages, disk images and installers,
# downloaded into Downloads go to macOS and open there. That waits for a
# person who has a macOS guest, which is when its token is in their config.
# One opened in Files gets there through the package portal (packages.nix).
{ pkgs, ... }:

{
  environment.systemPackages = [ pkgs.app-windows ];

  # A disk image or package a browser downloads here opens in macOS, as it
  # would have on a Mac. The watcher is a look at the folder every two
  # seconds, so a download counts once it stops growing; one that comes
  # while macOS is off is handed over once it is up.
  systemd.user.services.app-windows-downloads = {
    description = "Hand downloaded Mac packages to macOS";
    wantedBy = [ "graphical-session.target" ];
    partOf = [ "graphical-session.target" ];
    unitConfig.ConditionPathExists = "%h/.config/app-windows/macos/token";
    serviceConfig = {
      ExecStart = "${pkgs.app-windows}/bin/app-windows watch %h/Downloads";
      Restart = "on-failure";
      RestartSec = 10;
    };
  };
}
