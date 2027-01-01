# The network's printers in every app's print dialog (docs/peripherals.md).
# CUPS's library and GTK look for printers with Avahi, over D-Bus, and nothing
# else. Avahi would be a second responder beside systemd-resolved (network.nix),
# so losos-avahi has its name on the bus instead and asks resolved. D-Bus
# starts it with the first print dialog.
#
# It only looks: a printer that a person picks gets its queue from the CUPS that
# has the USB printers' too (peripherals-printers.nix), and nothing is announced.
{ lib, pkgs, ... }:

let
  busName = "org.freedesktop.Avahi";
  user = "losos-avahi";
  bus = pkgs.runCommand "losos-avahi-bus" { } ''
    install -Dm644 ${pkgs.writeText "service" ''
      [D-BUS Service]
      Name=${busName}
      Exec=${lib.getExe' pkgs.coreutils "false"}
      User=${user}
      SystemdService=losos-avahi.service
    ''} $out/share/dbus-1/system-services/${busName}.service
    install -Dm644 ${pkgs.writeText "policy" ''
      <!DOCTYPE busconfig PUBLIC
        "-//freedesktop//DTD D-BUS Bus Configuration 1.0//EN"
        "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
      <busconfig>
        <policy user="${user}">
          <allow own="${busName}"/>
        </policy>
        <policy context="default">
          <allow send_destination="${busName}"/>
        </policy>
      </busconfig>
    ''} $out/share/dbus-1/system.d/${busName}.conf
  '';
in
{
  services.dbus.packages = [ bus ];

  users.users.${user} = {
    isSystemUser = true;
    group = user;
  };
  users.groups.${user} = { };

  systemd.services.losos-avahi = {
    description = "Find printers on the network for print dialogs";
    after = [ "systemd-resolved.service" ];
    serviceConfig = {
      Type = "dbus";
      BusName = busName;
      ExecStart = lib.getExe pkgs.losos-avahi;
      User = user;
      Restart = "on-failure";
      # A thread for each question that is open.
      TasksMax = 1024;
      CapabilityBoundingSet = "";
      LockPersonality = true;
      MemoryDenyWriteExecute = true;
      NoNewPrivileges = true;
      PrivateDevices = true;
      PrivateNetwork = true;
      PrivateTmp = true;
      ProcSubset = "pid";
      ProtectClock = true;
      ProtectControlGroups = true;
      ProtectHome = true;
      ProtectHostname = true;
      ProtectKernelLogs = true;
      ProtectKernelModules = true;
      ProtectKernelTunables = true;
      ProtectProc = "invisible";
      ProtectSystem = "strict";
      RestrictAddressFamilies = [ "AF_UNIX" ];
      RestrictNamespaces = true;
      RestrictRealtime = true;
      SystemCallArchitectures = "native";
      SystemCallFilter = [ "@system-service" ];
      UMask = "0077";
    };
  };
}
