# The way in for machines' windows (docs/hypervisor.md, "A machine's
# windows"): each machine's waypipe connects to vsock port 7350, and the
# connection goes to the desktop of the person the machine was made for, or
# to whoever is in front when it is nobody's.
#
# systemd holds the port from boot. Any account may listen from 1024 up, and
# people's machines have this number on their own disks, so it cannot move to
# one only root may use: a program that took it, or the first of two people
# signed in, would have everybody's windows.
{
  config,
  lib,
  pkgs,
  ...
}:

{
  systemd.sockets.losos-machine-windows = {
    description = "Machines' windows";
    wantedBy = [ "sockets.target" ];
    socketConfig = {
      ListenStream = "vsock::7350";
      Accept = true;
      # One connection for each open app. No one machine can take every
      # place, nor, with a flood of them, have the port given up.
      MaxConnections = 1024;
      MaxConnectionsPerSource = 128;
      TriggerLimitIntervalSec = 0;
    };
  };
  systemd.services."losos-machine-windows@" = {
    description = "Bring a machine's window to its person's desktop";
    unitConfig.CollectMode = "inactive-or-failed";
    path = [
      config.virtualisation.libvirtd.package
      config.systemd.package
    ];
    environment.LIBVIRT_DEFAULT_URI = "qemu:///system";
    serviceConfig = {
      ExecStart = "${lib.getExe pkgs.losos-portal} windows";
      StandardInput = "socket";
      StandardOutput = "journal";
      StandardError = "journal";
      # Root to ask libvirt whose machine it is and to become that person.
      CapabilityBoundingSet = [
        "CAP_SETUID"
        "CAP_SETGID"
      ];
      NoNewPrivileges = true;
      ProtectSystem = "strict";
      # Not ProtectHome, which hides /run/user as well.
      InaccessiblePaths = [
        "-/home"
        "-/root"
      ];
      PrivateTmp = true;
      RestrictAddressFamilies = [ "AF_UNIX" ];
    };
  };
}
