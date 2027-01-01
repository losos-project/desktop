# derisk's session, lock screen, login screen, portal backend, display manager
# and setup from its Flatpak, org.derisk.Shell, so that a fix to them does not
# wait for an image (docs/derisk-from-flatpak.md).
#
# They run on the computer itself, not in Flatpak's sandbox: a login screen
# and a session need PAM, the display and the input devices. The Flatpak's
# files are mounted at /app, where its programs look for their libraries.
#
# The image's copy stays, and is used when there is no Flatpak (as at a first
# start without a network), when the image's is newer, and when the Flatpak's
# does not work here. So nobody is left without a login screen.
#
# derisk-files.nix looks whether the Flatpak may be used, before this does.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.losos.desktop;
  run = import ./derisk-run.nix { inherit lib pkgs; };
in
{
  options.losos.desktop.deriskRun = lib.mkOption {
    type = lib.types.path;
    internal = true;
    readOnly = true;
    default = run;
    description = ''
      Starts a program of derisk's package from the copy in use: its name and
      arguments follow. With `--watch` in front, the image's copy takes over
      when the Flatpak's fails at once. Root gets the image's copy, unless
      `--as-root` is in front, as it is for derisk's own services.
    '';
  };

  options.losos.desktop.deriskFromFlatpak = lib.mkOption {
    type = lib.types.bool;
    default = config.services.flatpak.enable && config.losos.flatpak.url != null;
    defaultText = lib.literalMD "whether the system has the LosOS Flatpak remote";
    description = "Whether derisk starts from its Flatpak when that is installed and works.";
  };

  config = lib.mkMerge [
    {
      # `derisk` in a terminal is the one the session runs.
      environment.systemPackages = [
        (lib.hiPrio (
          pkgs.writeShellScriptBin "derisk" ''
            exec ${run} derisk "$@"
          ''
        ))
      ];

      systemd.user.services.xdg-desktop-portal-derisk.serviceConfig.ExecStart = [
        ""
        "${run} --watch xdg-desktop-portal-derisk"
      ];
    }

    (lib.mkIf cfg.deriskFromFlatpak {
      # Once a start: what runs from /app would lose its files in a change, so
      # an update of the Flatpak is used from the next start on.
      systemd.services.losos-derisk = {
        description = "derisk's Flatpak, for the login screen and the session";
        wantedBy = [ "graphical.target" ];
        before = [
          "derisk-setup.service"
          "derisk-display-manager.service"
        ];
        after = [ "losos-derisk-files.service" ];
        restartIfChanged = false;
        stopIfChanged = false;
        serviceConfig = {
          Type = "notify";
          # Without a Flatpak to hold, it ends.
          RemainAfterExit = true;
          Restart = "on-failure";
          TimeoutStartSec = 60;
          # Which versions failed here.
          StateDirectory = "losos-derisk";
          # No setting that gives it mounts of its own: everyone has to see
          # its mount.
          ExecStart = lib.escapeShellArgs [
            (lib.getExe pkgs.losos-derisk)
            "hold"
            "--image"
            pkgs.derisk
            "--glibc"
            pkgs.glibc.version
          ];
        };
      };
    })
  ];
}
