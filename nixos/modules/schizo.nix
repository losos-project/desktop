# Schizo mode (docs/schizo-mode.md): every connection this PC and its
# machines make goes through Tor, by way of a gateway machine built like
# Whonix's Gateway (nixos/guest/tor-gateway.nix), or does not go at all.
#
# It is off until someone turns it on, in Settings' Network page or with
# `losos-schizo on`, and stays as they left it across restarts and updates:
# the choice is a file, /var/lib/losos/schizo, and every unit of it starts
# only while it is there. On, the host
#
#  - drops everything it would send anywhere but to the gateway, to its own
#    machines and to the network's DHCP server, before NetworkManager has
#    brought a single link up (the kill switch);
#  - routes its own connections, and its machines' on their network,
#    to the gateway's inside address, where Tor takes them;
#  - asks the gateway for every name, through the ad blocker's forwarder
#    when it runs;
#  - gives every network a random MAC address and sends no host name to
#    its DHCP server;
#  - starts the gateway, whose own uplink is the only thing the host still
#    forwards to the internet.
#
# It fails closed. The kill switch is the guarantee, the routing only what
# makes things work: with the gateway stopped, crashed or still starting,
# the route to it leads nowhere and every other way out is dropped, so
# nothing leaves at all. UDP other than DNS and all of IPv6 have no way
# through Tor, and are dropped too.
#
# Here are the gateway and the random MAC addresses. schizo-kill-switch.nix
# is the kill switch, schizo-network.nix the route to the gateway and its DNS,
# schizo-command.nix what turns the mode on and off, and schizo-kernel.nix the
# kernel's command line for it.
{
  config,
  lib,
  pkgs,
  modulesPath,
  ...
}:

let
  addresses = import ./schizo-addresses.nix;
  inherit (addresses) inside uplink edge;
  inherit (import ./schizo-host.nix { inherit config; })
    flag
    name
    partOf
    ;

  # A random MAC address on every network and no host name in DHCP: the
  # network the PC is on learns nothing that would tell it apart from the
  # next time. Defaults, so a profile someone set otherwise keeps its own, and
  # for network cards alone: the host's bridges keep theirs. The network
  # machine does this for the cards it has (losos-netd).
  identity = pkgs.writeText "90-losos-schizo.conf" ''
    [connection-losos-schizo]
    match-device=type:ethernet,type:wifi
    ethernet.cloned-mac-address=random
    wifi.cloned-mac-address=random
    ipv4.dhcp-send-hostname=false
    ipv6.dhcp-send-hostname=false
  '';
  nmConf = "/run/NetworkManager/conf.d/90-losos-schizo.conf";
in
{
  imports = [
    ./vm-call.nix
    ./schizo-kill-switch.nix
    ./schizo-network.nix
    ./schizo-command.nix
    ./schizo-switch.nix
    ./schizo-kernel.nix
    ./schizo-progress.nix
  ];

  config = {
    systemd.targets.losos-schizo = {
      description = "Schizo mode: every connection through Tor";
      wantedBy = [ "multi-user.target" ];
      unitConfig.ConditionPathExists = flag;
    };

    # Before NetworkManager reads its configuration, so the first link it
    # brings up already has a random address.
    systemd.services.losos-schizo-identity = lib.recursiveUpdate partOf {
      description = "Schizo mode's random MAC addresses";
      before = [ "NetworkManager.service" ];
      serviceConfig = {
        Type = "oneshot";
        RemainAfterExit = true;
        ExecStart = "${pkgs.coreutils}/bin/install -D -m 0644 ${identity} ${nmConf}";
        ExecStop = "${pkgs.coreutils}/bin/rm -f ${nmConf}";
      };
    };

    losos.serviceMachines.${name} = {
      module = ../guest/tor-gateway.nix;
      title = "Schizo mode's Tor gateway";
      memory = 384;
      inherit (addresses.gateway) cid;
      # Tor's guards and what it knows of the network: a few MiB.
      stateSize = "256M";
      # The edge to leave Tor through, which whoever chose it writes here
      # (docs/schizo-mode.md, "Through an edge"): read-only in the gateway,
      # and the one directory of the host's it sees besides the store.
      folders.${edge.share} = edge.hostDir;
      interfaces = [
        {
          inherit (uplink) bridge;
          mac = addresses.gateway.uplinkMac;
        }
        {
          inherit (inside) bridge;
          mac = addresses.gateway.insideMac;
        }
      ];
    };
    # `losos-schizo status` looks for the file, which holds credentials, so
    # only root and QEMU, which reads it for the gateway, may open it. What
    # is made in here gets QEMU's group from the folder.
    systemd.tmpfiles.rules = [ "d ${edge.hostDir} 2751 root losos-vm-${name} -" ];
    systemd.services."losos-service-machine-${name}" = lib.recursiveUpdate partOf {
      requires = [ "losos-schizo-network.service" ];
      after = [ "losos-schizo-network.service" ];
    };
  };
}
