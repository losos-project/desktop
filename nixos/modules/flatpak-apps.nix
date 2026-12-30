# Flatpak on a PC: its apps are installed on the host, and each runs under
# Flatpak's own sandbox with less than it asks for, or in a libkrun machine
# where the person wants one (docs/app-machines.md). `flatpak` here is
# losos-app-machine's, which opens an app so and hands every other command
# to Flatpak. Flatpak writes a plain `flatpak` into the launchers it makes,
# and /run/current-system/sw/bin/flatpak into D-Bus services, so this one
# command is what opens an app from anywhere.
#
# Rootless Podman, which starts the machines, is windows-apps.nix's.
#
# An app that may use sound has a sound server of the apps' own: the
# person's loads modules, writes files and opens ports for whoever connects
# (flatpak-sound.conf, flatpak-sound-access.lua).
#
# Apps shared one machine before, `flatpak`. A PC that updates into
# this may still have it: each administrator's next sign-in brings the apps
# and their data out of it, once (flatpak-leave-machine.sh).
{
  config,
  lib,
  pkgs,
  ...
}:

let
  pipewire = config.services.pipewire;

  # PipeWire's own, with flatpak-sound.conf over it, and nothing the computer
  # or the person sets for the other server.
  soundConfig = pkgs.linkFarm "losos-app-machine-sound" {
    "pipewire-pulse.conf" = "${pipewire.package}/share/pipewire/pipewire-pulse.conf";
    "pipewire-pulse.conf.d/losos.conf" = ./flatpak-sound.conf;
  };

  leaveArchive = pkgs.writeShellApplication {
    name = "losos-flatpak-leave-archive";
    runtimeInputs = [
      config.systemd.package
      pkgs.coreutils
      pkgs.jq
    ];
    text = builtins.readFile ./flatpak-leave-archive.sh;
  };
  leave = pkgs.writeShellApplication {
    name = "losos-flatpak-leave-machine";
    runtimeInputs = [
      config.systemd.package
      pkgs.coreutils
      pkgs.findutils
      pkgs.gnugrep
      pkgs.gnused
      pkgs.gnutar
      leaveArchive
      pkgs.losos-app-machine.flatpak
    ];
    text = builtins.readFile ./flatpak-leave-machine.sh;
  };
in
{
  imports = [ ./flatpak.nix ];

  # Ahead of Flatpak's own, which services.flatpak installs.
  environment.systemPackages = [ (lib.hiPrio pkgs.losos-app-machine.flatpak) ];

  # The sandboxes an app starts through Flatpak's portal, as Chromium's tabs
  # are, belong where the app is and not in the host's network.
  systemd.user.services.flatpak-portal.environment.FLATPAK =
    "${pkgs.losos-app-machine.flatpak}/libexec/flatpak-for-portal";

  # An app's own secret, which it locks its passwords with. The keyring says
  # it is for GNOME alone, so without this no app has the portal. The
  # portal machine sets every other portal in this file. Without it,
  # xdg-desktop-portal reads on to derisk's own.
  xdg.portal.config.derisk."org.freedesktop.impl.portal.Secret" = [ "gnome-keyring" ];

  services.pipewire.wireplumber.configPackages = [
    (pkgs.linkFarm "losos-app-machine-sound-access" {
      "share/wireplumber/wireplumber.conf.d/flatpak-sound-access.conf" = ./flatpak-sound-access.conf;
      "share/wireplumber/scripts/client/flatpak-sound-access.lua" = ./flatpak-sound-access.lua;
    })
  ];

  # Where losos-app-machine looks for it (src/losos-app-machine/src/person.rs).
  # Without it, apps are silent.
  systemd.user.sockets.losos-app-machine-sound = lib.mkIf pipewire.pulse.enable {
    description = "Sound for Flatpak apps";
    unitConfig.ConditionUser = "!root";
    wantedBy = [ "sockets.target" ];
    socketConfig = {
      ListenStream = "%t/losos-app-machine/sound";
      DirectoryMode = "0700";
      SocketMode = "0600";
    };
  };
  systemd.user.services.losos-app-machine-sound = lib.mkIf pipewire.pulse.enable {
    description = "Sound for Flatpak apps";
    unitConfig.ConditionUser = "!root";
    requires = [ "losos-app-machine-sound.socket" ];
    bindsTo = [ "pipewire.service" ];
    wants = [ "pipewire-session-manager.service" ];
    after = [
      "pipewire.service"
      "pipewire-session-manager.service"
    ];
    environment = {
      PIPEWIRE_CONFIG_DIR = soundConfig;
      PULSE_RUNTIME_PATH = "%t/losos-app-machine";
    };
    serviceConfig = {
      ExecStart = "${pipewire.package}/bin/pipewire-pulse";
      Restart = "on-failure";
      Slice = "session.slice";
      # It parses what apps send, and of the person's it needs PipeWire alone.
      ProtectHome = "tmpfs";
      BindReadOnlyPaths = "%t/pipewire-0";
      # The folder of its socket has to be there. The apps' own are not.
      TemporaryFileSystem = "%t/losos-app-machine";
      ProtectSystem = "strict";
      PrivateTmp = true;
      RestrictAddressFamilies = "AF_UNIX";
      # As pipewire-pulse.service has them.
      LockPersonality = true;
      MemoryDenyWriteExecute = true;
      NoNewPrivileges = true;
      RestrictNamespaces = true;
      SystemCallArchitectures = "native";
      SystemCallFilter = "@system-service";
    };
  };

  # An administrator's, whom polkit lets manage machines without asking;
  # anyone else would be asked for a password by a dialog they did not open.
  systemd.user.services.losos-flatpak-leave-machine = {
    description = "Bring your Flatpak apps and their data out of the Flatpak machine";
    unitConfig.ConditionUser = "!@system";
    wantedBy = [ "graphical-session.target" ];
    after = [ "graphical-session.target" ];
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
