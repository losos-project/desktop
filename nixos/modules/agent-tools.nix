# The host's half of the tools channel of the Agent's machine (agent.nix,
# docs/agent.md, "The tools channel"): derisk's desktop tools and web links,
# for each person's machine from their own session.
#
# Every machine connects to one vsock port, which root listens on: systemd
# holds it from boot, and no account may listen under 1024, so none can
# answer in another's place. Each connection gets a service that looks up
# whose machine it is by the address the kernel stamps on it, becomes that
# person, and hands the request to their session's socket in their runtime
# folder. The session decides what reaches the desktop.
{ lib, pkgs, ... }:

let
  channels = lib.getExe pkgs.losos-agent-machine;
in
{
  systemd.sockets.losos-agent-machine-tools = {
    description = "The desktop's tools, for the Agent's machines";
    wantedBy = [ "sockets.target" ];
    socketConfig = {
      # losos-agent-machine's Port::Tools.
      ListenStream = "vsock::365";
      Accept = true;
      # No one machine can take every place, nor, with a flood of
      # connections, have the port given up: they wait instead.
      MaxConnections = 256;
      MaxConnectionsPerSource = 16;
      TriggerLimitIntervalSec = 0;
    };
  };
  systemd.services."losos-agent-machine-tools@" = {
    description = "Hand a request of an Agent's machine to its person's session";
    unitConfig.CollectMode = "inactive-or-failed";
    serviceConfig = {
      ExecStart = "${channels} deliver";
      StandardInput = "socket";
      StandardOutput = "journal";
      StandardError = "journal";
      # Root to become the person whose machine it is, and for nothing else.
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
      PrivateDevices = true;
      ProtectClock = true;
      ProtectHostname = true;
      ProtectKernelLogs = true;
      ProtectKernelTunables = true;
      ProtectKernelModules = true;
      ProtectControlGroups = true;
      RestrictAddressFamilies = [ "AF_UNIX" ];
      RestrictNamespaces = true;
      RestrictRealtime = true;
      RestrictSUIDSGID = true;
      LockPersonality = true;
      MemoryDenyWriteExecute = true;
      SystemCallArchitectures = "native";
      SystemCallFilter = [ "@system-service" ];
    };
  };

  # The person's end, for as long as their session runs.
  systemd.user.services.losos-agent-tools = {
    description = "Let the Agent's machine use the desktop's tools";
    wantedBy = [ "graphical-session.target" ];
    partOf = [ "graphical-session.target" ];
    after = [ "graphical-session.target" ];
    serviceConfig = {
      ExecStart = "${channels} tools";
      Restart = "on-failure";
      RestartSec = 5;
    };
  };
}
