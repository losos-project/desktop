# The network machine's links to the host (network-machine.nix): the two
# bridges NetworkManager keeps, and the way out through the cards the host had
# to keep.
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
  inherit (addresses)
    name
    up
    wan
    share
    reached
    ;
  ports = lib.concatMapStringsSep ", " toString reached.ports;
in
{
  config = lib.mkIf config.losos.machines.network.enable {
    # The bridges are there, for the machines that are put on them, and the
    # networks the host had saved are shared once for the machine to take in.
    systemd.services.losos-network-links = {
      description = "The network machine's links to the host";
      after = [ "NetworkManager.service" ];
      path = [
        pkgs.coreutils
        pkgs.iproute2
      ];
      serviceConfig = {
        Type = "oneshot";
        RemainAfterExit = true;
        StateDirectory = "losos-network";
      };
      script = ''
        # Waits for NetworkManager to have made them.
        for _ in $(seq 60); do
          ip link show ${up.bridge} >/dev/null 2>&1 && ip link show ${wan.bridge} >/dev/null 2>&1 && break
          sleep 0.5
        done

        # QEMU reads the share as the machine's user, so the copies are that
        # user's alone.
        if [ ! -e "$STATE_DIRECTORY/imported" ]; then
          mkdir -p ${share}/import
          for file in /etc/NetworkManager/system-connections/*.nmconnection; do
            [ -e "$file" ] && install -m 0600 -o losos-vm-${name} "$file" ${share}/import/
          done
          chown losos-vm-${name} ${share}/import
          chmod 0700 ${share}/import
          touch "$STATE_DIRECTORY/imported"
        fi
      '';
    };

    systemd.tmpfiles.rules = [ "d ${share} 0755 root root -" ];

    networking.networkmanager = {
      # The host's link to the machine, with the machine as its router and
      # nothing else. Bridges with no address of their own on the far side:
      # the machine's unit puts its card on each (service-machine-card.nix).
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

    networking.firewall.interfaces.${up.bridge}.allowedTCPPorts = reached.ports;

    # The machine's traffic out through the host's cards, behind the host's
    # address there, and nothing of the host's own: only the machine's link
    # is let through, and only out. In comes what the networks may reach of the
    # host's, by way of the machine like everything else.
    networking.nftables.tables.losos-network = {
      family = "ip";
      content = ''
        chain forward {
          type filter hook forward priority filter; policy accept;
          iifname "${wan.bridge}" oifname { "${up.bridge}", "virbr*", "vnet*" } drop
          oifname "${wan.bridge}" ct state != { established, related } ct status & dnat == 0 drop
        }
        chain prerouting {
          type nat hook prerouting priority dstnat;
          iifname "losos-*" accept
          iifname { "lo", "virbr*", "vnet*", "podman*" } accept
          fib daddr type local ip saddr { ${lib.concatStringsSep ", " reached.from} } tcp dport { ${ports} } dnat to ${wan.machine}
        }
        chain postrouting {
          type nat hook postrouting priority srcnat;
          ip saddr ${wan.network}/${toString wan.prefix} oifname != "${wan.bridge}" masquerade
        }
      '';
    };
  };
}
