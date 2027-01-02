# Danube, the web browser (docs/danube.md): the Flatpak org.losos.Danube from
# the LosOS remote, which flatpak-losos-apps.nix installs with derisk's apps.
# CI builds it every day against Arch's WPE WebKit (src/danube/flatpak), so this
# image has only what the browser needs of the computer.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  id = "org.losos.Danube";

  danube = pkgs.writeShellApplication {
    name = "danube";
    runtimeInputs = [
      config.services.flatpak.package
      pkgs.coreutils
      pkgs.gnugrep
      pkgs.libnotify
    ];
    text = builtins.readFile ./danube.sh;
  };

  # What it gets back of what every Flatpak loses (flatpak-sandbox.nix).
  permissions = {
    Context.filesystems = lib.concatMapStrings (folder: "${folder};") [
      "xdg-download:create"
      # The theme and the top bar's menus, where derisk gives an app in a
      # sandbox only what is the app's.
      "xdg-run/derisk-apps:ro"
      # Where danube-keys listens. A socket can be used in a folder that is
      # only to be read, and not replaced.
      "xdg-run/danube-keys:ro"
      # The content blockers that losos-adblock makes (adblock.nix).
      "/var/lib/losos-adblock:ro"
    ];
    "Session Bus Policy"."org.freedesktop.Notifications" = "talk";
  };
in
{
  config = lib.mkIf (config.losos.flatpak.url != null) {
    environment.systemPackages = [ danube ];
    environment.etc."flatpak/overrides/losos/${id}".source =
      (pkgs.formats.ini { }).generate id permissions;

    # The security keys. No device of this computer's is in the sandbox, so
    # Danube asks this, which checks that the site may ask.
    systemd.user.sockets.danube-keys = {
      description = "Danube's security key requests";
      wantedBy = [ "sockets.target" ];
      socketConfig = {
        ListenStream = "%t/danube-keys/socket";
        DirectoryMode = "0700";
        SocketMode = "0600";
      };
    };
    systemd.user.services.danube-keys = {
      description = "Ask the security keys for Danube";
      serviceConfig = {
        ExecStart = lib.getExe pkgs.danube-keys;
        Slice = "background.slice";
      };
    };

    # Danube had a machine of its own before, with the person's logins on its
    # disk. It stays, as one of theirs: the Machines app lists it, and deletes
    # it when told to. Its disc went with the image that had it, and the
    # machine would not start without.
    systemd.services.losos-danube-old-machine = {
      description = "Leave the machine that Danube was in to its owner";
      wantedBy = [ "multi-user.target" ];
      before = [ "losos-system-machines.service" ];
      unitConfig.ConditionPathExists = "/var/lib/losos-machine-definitions/danube/machine.xml";
      path = [
        config.systemd.package
        pkgs.coreutils
        pkgs.gnused
      ];
      serviceConfig.Type = "oneshot";
      script = builtins.readFile ./danube-old-machine.sh;
    };
  };
}
