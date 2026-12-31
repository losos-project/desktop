# The LosOS app, beside the `losos` client in the LosOS boxes machine
# (losos-boxes.nix, docs/losos-boxes.md): a box's panes in a window, and the
# files of a box kept in a folder.
#
# It is the Flatpak that the LosOS repository builds for every release, from
# the remote on that project's site, so a new release arrives without a new
# image. Flatpak checks it against the key in losos-app.flatpakrepo.
{ config, lib, ... }:

let
  app = "us.dasmat.losos.companion";
  flatpak = config.services.flatpak.package;
in
{
  config = lib.mkIf (config.losos.flatpak.url != null) {
    # The remote also has a copy of Flathub's runtime, for computers without
    # Flathub. --no-use-for-deps keeps that away from the hardened one.
    # Without a network, as in flatpak.nix.
    systemd.services.flatpak-losos-app = {
      description = "Add the LosOS app's Flatpak remote";
      wantedBy = [ "multi-user.target" ];
      # After the other remotes, as flatpak-losos-remote.nix says.
      after = [ "flatpak-losos.service" ];
      serviceConfig = {
        Type = "oneshot";
        RemainAfterExit = true;
        PrivateNetwork = true;
        ExecStart = "${flatpak}/bin/flatpak remote-add --system --if-not-exists --no-use-for-deps --prio=0 losos-app ${./losos-app.flatpakrepo}";
      };
    };

    losos.flatpak.apps.losos-app = [ app ];

    # The folder it syncs boxes into, which flatpak-sandbox.nix takes from
    # every app. Without this one the files would be in the app's own home,
    # where nobody finds them. It asks for Downloads, as others do.
    environment.etc."flatpak/overrides/losos-app/${app}".text = ''
      [Context]
      filesystems=~/LosOS boxes:create;
    '';
  };
}
