# Addresses and names for the machines on virbr0 (machine-networks.nix):
# dnsmasq, with DHCP, and DNS that asks the host's own resolver. Its leases are
# in /var/lib/losos-machine-network/leases, which the machines' label filter
# and the LosOS boxes' relay read (src/losos-machine-leases).
{
  config,
  lib,
  pkgs,
  ...
}:

let
  addresses = import ./network-addresses.nix;
  user = "losos-machine-dns";
  state = "losos-machine-network";
in
{
  options.losos.machineNames = lib.mkOption {
    type = lib.types.listOf lib.types.path;
    default = [ ];
    description = ''
      Folders of hosts files whose names the machines' DNS answers, read
      again whenever a file in one changes.
    '';
  };

  config = {
    users.users.${user} = {
      isSystemUser = true;
      group = user;
    };
    users.groups.${user} = { };

    systemd.services.losos-machine-dns = {
      description = "The machines' addresses and names";
      wantedBy = [ "multi-user.target" ];
      bindsTo = [ "losos-bridge-virbr0.service" ];
      after = [ "losos-bridge-virbr0.service" ];
      serviceConfig = {
        ExecStart = lib.escapeShellArgs (
          [
            (lib.getExe pkgs.dnsmasq)
            "--keep-in-foreground"
            "--conf-file=/dev/null"
            "--pid-file="
            "--no-hosts"
            "--strict-order"
            "--bind-dynamic"
            "--interface=virbr0"
            "--except-interface=lo"
            "--dhcp-authoritative"
            "--dhcp-no-override"
            "--dhcp-range=${addresses.machines}.2,${addresses.machines}.254,255.255.255.0"
            "--dhcp-lease-max=253"
            "--dhcp-leasefile=/var/lib/${state}/leases"
          ]
          ++ map (folder: "--hostsdir=${folder}") config.losos.machineNames
        );
        Restart = "on-failure";
        User = user;
        StateDirectory = state;
        AmbientCapabilities = [
          "CAP_NET_ADMIN"
          "CAP_NET_BIND_SERVICE"
          "CAP_NET_RAW"
        ];
        CapabilityBoundingSet = [
          "CAP_NET_ADMIN"
          "CAP_NET_BIND_SERVICE"
          "CAP_NET_RAW"
        ];
        NoNewPrivileges = true;
        ProtectSystem = "strict";
        ProtectHome = true;
        PrivateTmp = true;
        PrivateDevices = true;
        ProtectProc = "invisible";
        ProtectClock = true;
        ProtectControlGroups = true;
        ProtectHostname = true;
        ProtectKernelLogs = true;
        ProtectKernelModules = true;
        ProtectKernelTunables = true;
        LockPersonality = true;
        MemoryDenyWriteExecute = true;
        RestrictNamespaces = true;
        RestrictRealtime = true;
        RestrictSUIDSGID = true;
        RestrictAddressFamilies = [
          "AF_INET"
          "AF_INET6"
          "AF_NETLINK"
          "AF_UNIX"
        ];
        SystemCallArchitectures = "native";
        SystemCallFilter = [ "@system-service" ];
      };
    };
  };
}
