# Flatpak on a PC: its apps are installed on the host and each runs in a
# machine of its own (docs/app-machines.md). `flatpak` here is
# losos-app-machine's, which opens an app in a libkrun machine and hands
# every other command to Flatpak. Flatpak writes a plain `flatpak` into the
# launchers it makes, and /run/current-system/sw/bin/flatpak into D-Bus
# services, so this one command is what opens an app from anywhere.
#
# Rootless Podman, which starts the machines, is windows-apps.nix's.
#
# Apps shared one libvirt machine before, `flatpak`. A PC that updates into
# this may still have it: each administrator's next sign-in brings the apps
# and their data out of it, once (flatpak-leave-machine.sh).
{
  config,
  lib,
  pkgs,
  ...
}:

let
  leave = pkgs.writeShellApplication {
    name = "losos-flatpak-leave-machine";
    runtimeInputs = [
      config.virtualisation.libvirtd.package
      pkgs.coreutils
      pkgs.findutils
      pkgs.gnugrep
      pkgs.gnused
      pkgs.gnutar
      pkgs.jq
      pkgs.losos-app-machine.flatpak
    ];
    text = builtins.readFile ./flatpak-leave-machine.sh;
  };
in
{
  imports = [ ./flatpak.nix ];

  # Ahead of Flatpak's own, which services.flatpak installs.
  environment.systemPackages = [ (lib.hiPrio pkgs.losos-app-machine.flatpak) ];

  # An administrator's, whom polkit lets manage machines without asking;
  # anyone else would be asked for a password by a dialog they did not open.
  systemd.user.services.losos-flatpak-leave-machine = {
    description = "Bring your Flatpak apps and their data out of the Flatpak machine";
    unitConfig.ConditionUser = "!@system";
    wantedBy = [ "graphical-session.target" ];
    after = [ "graphical-session.target" ];
    environment.LIBVIRT_DEFAULT_URI = "qemu:///system";
    serviceConfig = {
      Type = "exec";
      ExecCondition = "${pkgs.bash}/bin/bash -c '${pkgs.coreutils}/bin/id -nG | ${pkgs.gnugrep}/bin/grep -qw wheel'";
      ExecStart = lib.getExe leave;
      # The machine is running, or there is no network yet: the next
      # sign-in tries again.
      SuccessExitStatus = [ 75 ];
    };
  };
}
