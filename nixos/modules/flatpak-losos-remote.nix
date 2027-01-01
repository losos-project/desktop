# The LosOS Flatpak remote (flatpak-losos.nix) on a system: added at the first
# start, and at the list of the update channel that the system follows
# (update-source.nix). There is a list for each channel, with derisk's Flatpaks
# as of that channel's newest release.
#
# When someone picks another channel, derisk's apps become that channel's at
# once, older ones too. An older app does no harm: the session opens the
# image's copy while that is the newer one.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.losos.flatpak;
  source = config.services.losos-update-source;

  remote = pkgs.writeShellApplication {
    name = "losos-flatpak-remote";
    runtimeInputs = [
      config.services.flatpak.package
      pkgs.gnugrep
    ];
    text = ''
      ${source.followed}
      url=oci+${cfg.url}/$channel/
      flatpak remote-add --system --if-not-exists --prio=2 --title=LosOS \
        --gpg-import=${cfg.key} --signature-lookaside=${cfg.url}/signatures \
        losos "$url"
      remotes=$(flatpak remotes --system --columns=name,url)
      grep -qxF "losos"$'\t'"$url" <<< "$remotes" ||
        flatpak remote-modify --system --url="$url" \
          --signature-lookaside=${cfg.url}/signatures losos
    '';
  };
in
{
  options.losos.flatpak.key = lib.mkOption {
    type = lib.types.path;
    default = ./losos-gpgkey.asc;
    description = ''
      The public key that the LosOS Flatpak remote's images are signed with, as
      ASCII text.
    '';
  };

  config = lib.mkIf (cfg.url != null) {
    systemd.services.flatpak-losos = {
      description = "Add the LosOS Flatpak remote";
      wantedBy = [ "multi-user.target" ];
      # One remote at a time: each writes all of Flatpak's settings anew, and
      # two at once lose one of them.
      after = [
        "systemd-tmpfiles-setup.service"
        "flatpak-flathub.service"
        "flatpak-flatpark.service"
      ];
      serviceConfig = {
        Type = "oneshot";
        RemainAfterExit = true;
        PrivateNetwork = true;
        ExecStart = lib.getExe remote;
      };
    };

    systemd.paths.flatpak-losos-channel = {
      wantedBy = [ "multi-user.target" ];
      pathConfig.PathChanged = source.stateFile;
    };
    systemd.services.flatpak-losos-channel = {
      description = "Give the LosOS Flatpak remote the update channel's list";
      serviceConfig.Type = "oneshot";
      # systemd does not see the file change while this runs, so it looks again
      # before it ends. Both in one call, so that the second starts after the
      # first.
      script = ''
        given=
        while channel=$(cat ${source.stateFile}) && [ "$channel" != "$given" ]; do
          given=$channel
          systemctl restart flatpak-losos.service ${
            lib.optionalString (cfg.apps.losos != [ ]) "flatpak-losos-install.service"
          }
        done
      '';
    };
  };
}
