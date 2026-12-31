# The small desktop that app-trial shows windows on, as parts of kit.nix's and
# systems.nix's folders. `pkgs` is the flake's legacyPackages.
pkgs:
let
  desktop = pkgs.buildEnv {
    name = "app-trial-desktop";
    # util-linux for setpriv: an account can't reach what root has installed.
    paths = with pkgs; [
      dbus
      gnome-keyring
      grim
      sway-unwrapped
      xdg-desktop-portal
      xdg-desktop-portal-gtk
      xwayland
      util-linux
    ];
    pathsToLink = [
      "/bin"
      "/share"
    ];
  };
in
{
  bin = "${desktop}/bin";
  share = "${desktop}/share";
  "dbus-1/session.conf" = "${pkgs.dbus}/share/dbus-1/session.conf";
}
