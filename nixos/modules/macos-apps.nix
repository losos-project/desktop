# macOS app support (docs/macos-apps.md): macOS apps as windows of their
# own on the desktop. Each person who opens it gets a macOS of
# their own, in a rootless Podman container of theirs (dockur/macos, a QEMU
# with KVM and Reims vGPU), and app-windows shows its windows here
# (nixos/pkgs/macos-app-support.nix). Podman and its subordinate IDs are
# windows-apps.nix's, which every x86-64 PC has.
#
# dockur/macos runs the Intel macOS, so this is x86-64 only. An Apple
# silicon Mac runs arm64 macOS in QEMU's vmapple machine instead
# (docs/macos-arm64.md).
{
  config,
  lib,
  pkgs,
  ...
}:

{
  environment.systemPackages = [ pkgs.macos-app-support ];

  # The setup, as each person's own unit, which the app starts when macOS
  # is not up and which carries on while nothing is open: macOS downloads
  # from Apple and installs itself for most of an hour the first time.
  # Podman and newuidmap come from the user manager's PATH, which NixOS's
  # default one for a unit would hide.
  systemd.user.services.macos-app-support-setup = {
    description = "Set up macOS for macOS app support";
    wants = [ "losos-stay-awake@macos-app-support-setup.service" ];
    enableDefaultPath = false;
    serviceConfig = {
      Type = "exec";
      ExecStart = lib.getExe pkgs.macos-app-support.setup;
    };
    # As Windows' (windows-apps.nix).
    postStop = ''
      [ "$EXIT_CODE" = killed ] ||
        ${pkgs.coreutils}/bin/rm -f "''${XDG_STATE_HOME:-$HOME/.local/state}/macos-app-support/unfinished"
    '';
  };

  # Goes on with a first setup that was cut off, as Windows' does.
  systemd.user.services.macos-app-support-resume = {
    description = "Go on setting up macOS";
    wantedBy = [ "graphical-session.target" ];
    after = [ "graphical-session.target" ];
    unitConfig.ConditionPathExists = "%S/macos-app-support/unfinished";
    enableDefaultPath = false;
    serviceConfig = {
      Type = "oneshot";
      ExecStartPre = [
        "-${lib.getExe pkgs.losos-container-close} macos-app-support macOS"
        "-${lib.getExe pkgs.macos-app-support-card}"
      ];
      ExecStart = "${lib.getExe pkgs.losos-app-support} macos resume";
    };
  };

  # PureDarwin, which a PC that is not a Mac can have instead: the person's
  # own QEMU, whether or not its window is open; when nobody uses it, it
  # falls asleep (guest-sleep.nix). Stopping the unit, as logging out does, shuts it down properly.
  systemd.user.services.puredarwin = {
    description = "PureDarwin";
    serviceConfig = {
      Type = "exec";
      ExecStart = "${lib.getExe pkgs.puredarwin} run";
      ExecStop = [
        "-${lib.getExe pkgs.losos-guest-sleep} wake puredarwin"
        "${lib.getExe pkgs.puredarwin} power-off"
      ];
      TimeoutStopSec = 90;
    };
  };

  assertions = [
    {
      assertion = config.virtualisation.podman.enable;
      message = "macos-apps.nix runs macOS in rootless Podman, which windows-apps.nix sets up.";
    }
  ];
}
