# The network machine's links to the host (network-machine.nix): the two
# bridges NetworkManager keeps, their networks in libvirt, and the way out
# through the cards the host had to keep.
#
# Where the IOMMU cannot fence a card off (none, or a group shared with
# something else), the card stays on the host and the topology does not
# change: NetworkManager on the host runs it with its routes in a table of
# their own, and the host routes only the machine's traffic there, over
# losos-wan0. The host's own connections and its machines' still go through
# the machine, its ad blocker and, in schizo mode, Tor. That is how it runs
# in a VM test, where there is nothing to hand through.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  addresses = import ./network-addresses.nix;
  inherit (addresses) up wan share;
  libvirt = config.virtualisation.libvirtd.package;

  # libvirt's view of the two bridges NetworkManager makes, so a machine's
  # card can be put on them by network name like any other.
  bridgeNetwork =
    link:
    pkgs.writeText "${link.libvirt}.xml" ''
      <network>
        <name>${link.libvirt}</name>
        <forward mode='bridge'/>
        <bridge name='${link.bridge}'/>
      </network>
    '';
in
{
  config = lib.mkIf config.losos.machines.network.enable {
    # The bridges' libvirt networks, defined from the image every boot, and
    # the networks the host had saved, shared once for the machine to take
    # in. Waits for NetworkManager to have made the bridges.
    systemd.services.losos-network-links = {
      description = "The network machine's links to the host";
      requires = [ "libvirtd.service" ];
      after = [
        "libvirtd.service"
        "NetworkManager.service"
      ];
      path = [
        libvirt
        pkgs.coreutils
        pkgs.gnused
        pkgs.iproute2
      ];
      environment.LIBVIRT_DEFAULT_URI = "qemu:///system";
      serviceConfig = {
        Type = "oneshot";
        RemainAfterExit = true;
        StateDirectory = "losos-network";
      };
      script = ''
        for _ in $(seq 60); do
          ip link show ${up.bridge} >/dev/null 2>&1 && ip link show ${wan.bridge} >/dev/null 2>&1 && break
          sleep 0.5
        done
        ${builtins.readFile ./define-network.sh}
        for net in ${bridgeNetwork up} ${bridgeNetwork wan}; do
          define_network "$net"
        done
        for net in ${up.libvirt} ${wan.libvirt}; do
          virsh -q net-autostart "$net" --disable >/dev/null 2>&1 || true
          [ "$(virsh -q net-info "$net" | sed -n 's/^Active: *//p')" = yes ] || virsh -q net-start "$net"
        done

        # QEMU reads the share as libvirt's QEMU user, so the copies are
        # that user's alone.
        if [ ! -e "$STATE_DIRECTORY/imported" ]; then
          mkdir -p ${share}/import
          for file in /etc/NetworkManager/system-connections/*.nmconnection; do
            [ -e "$file" ] && install -m 0600 -o qemu-libvirtd "$file" ${share}/import/
          done
          chown qemu-libvirtd ${share}/import
          chmod 0700 ${share}/import
          touch "$STATE_DIRECTORY/imported"
        fi
      '';
    };

    systemd.tmpfiles.rules = [ "d ${share} 0755 root root -" ];

    networking.networkmanager = {
      # The host's link to the machine, with the machine as its router and
      # nothing else. Bridges with no address of their own on the far side:
      # libvirt puts the machine's card on each (bridgeNetwork).
      ensureProfiles.profiles = {
        losos-up = {
          connection = {
            id = "losos-up";
            type = "bridge";
            interface-name = up.bridge;
            autoconnect = true;
            mdns = 0;
            llmnr = 0;
          };
          bridge.stp = false;
          ipv4 = {
            method = "manual";
            address1 = "${up.host}/${toString up.prefix},${up.machine}";
            # The main table, where the host's own connections look,
            # whatever the cards' connections default to below.
            route-table = 254;
          };
          ipv6.method = "disabled";
        };
        losos-wan = {
          connection = {
            id = "losos-wan";
            type = "bridge";
            interface-name = wan.bridge;
            autoconnect = true;
            mdns = 0;
            llmnr = 0;
          };
          bridge.stp = false;
          ipv4 = {
            method = "manual";
            address1 = "${wan.host}/${toString wan.prefix}";
            route-table = 254;
            # What comes in from the machine is routed by the cards' table.
            routing-rule1 = "priority ${toString wan.table} iif ${wan.bridge} table ${toString wan.table}";
          };
          ipv6.method = "disabled";
        };
      };
      settings = {
        # A card the host kept routes in its own table: the host's own
        # connections take the machine, and only the machine's are routed
        # to the cards (losos-wan's rule).
        connection = {
          "ipv4.route-table" = wan.table;
          "ipv6.route-table" = wan.table;
        };
      };
    };

    # The machine's traffic out through the host's cards, behind the host's
    # address there, and nothing of the host's own: only the machine's link
    # is let through, and only out.
    networking.nftables.tables.losos-network = {
      family = "ip";
      content = ''
        chain forward {
          type filter hook forward priority filter; policy accept;
          iifname "${wan.bridge}" oifname { "${up.bridge}", "virbr*", "vnet*" } drop
          oifname "${wan.bridge}" ct state != { established, related } drop
        }
        chain postrouting {
          type nat hook postrouting priority srcnat;
          ip saddr ${wan.network}/${toString wan.prefix} oifname != "${wan.bridge}" masquerade
        }
      '';
    };
  };
}
