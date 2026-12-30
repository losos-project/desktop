# The networks machines are on, kept by LosOS itself: a bridge each, and on
# the one most machines are on, virbr0, addresses, names and a way out
# (docs/hypervisor.md, "The machines' network").
#
#  - losos-bridge-<name>.service makes a bridge, with the host's address on
#    it when the host has one there;
#  - losos-machine-dns.service answers DHCP and DNS on virbr0
#    (machine-dns.nix);
#  - the nftables table `losos-machines` puts the machines behind the host's
#    address and lets nothing in to them from outside.
#
# libvirt only plugs a machine's card into a bridge that is there already:
# its networks here have no address, no DHCP and no rules of their own.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.losos.machineNetworks;
  addresses = import ./network-addresses.nix;
  bridge = "virbr0";
  subnet = "${addresses.machines}.0/24";

  # Those the host has no address on, and no business with.
  closed = lib.attrNames (lib.filterAttrs (_: network: network.address == null) cfg);
  closedSet = "{ ${lib.concatMapStringsSep ", " (name: ''"${name}"'') closed} }";

  unit = name: network: {
    description = "The machines' network ${name}";
    # Before libvirtd, which would make a virbr0 of its own.
    before = [ "libvirtd.service" ];
    path = [ pkgs.iproute2 ];
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
    };
    # A fixed address: a bridge without one takes on that of a card in it,
    # and the machines would lose the host whenever a machine stops. No
    # IPv6, which none of these networks has.
    script = ''
      ip link show ${name} >/dev/null 2>&1 ||
        ip link add ${name} address ${network.mac} type bridge stp_state 0 forward_delay 0
      echo 1 > /proc/sys/net/ipv6/conf/${name}/disable_ipv6
      ${lib.optionalString (network.address != null) "ip addr replace ${network.address} dev ${name}"}
      ip link set ${name} up
    '';
    preStop = "ip link del ${name} || true";
  };
in
{
  imports = [ ./machine-dns.nix ];

  options.losos.machineNetworks = lib.mkOption {
    default = { };
    description = "The bridges machines' network cards are on, by name.";
    type = lib.types.attrsOf (
      lib.types.submodule {
        options = {
          mac = lib.mkOption {
            type = lib.types.str;
            description = "The bridge's own MAC address.";
          };
          address = lib.mkOption {
            type = lib.types.nullOr lib.types.str;
            default = null;
            example = "10.139.122.1/24";
            description = "The host's address on it; none without.";
          };
        };
      }
    );
  };

  config = {
    losos.machineNetworks.${bridge} = {
      mac = "52:54:00:4c:1e:10";
      address = "${addresses.machines}.1/24";
    };

    # The machines' traffic leaves through the host.
    boot.kernel.sysctl."net.ipv4.ip_forward" = true;

    networking = {
      nftables = {
        enable = true;
        tables.losos-machines = {
          family = "inet";
          content = ''
            chain forward {
              type filter hook forward priority filter; policy accept;
              oifname "${bridge}" iifname != "${bridge}" ct state != { established, related } drop
              iifname "${bridge}" ip saddr != ${subnet} drop
              iifname "${bridge}" meta nfproto ipv6 drop
              ${lib.optionalString (closed != [ ]) ''
                iifname ${closedSet} drop
                oifname ${closedSet} drop
              ''}
            }
            chain postrouting {
              type nat hook postrouting priority srcnat;
              ip saddr ${subnet} ip daddr != { ${subnet}, 224.0.0.0/4, 255.255.255.255 } oifname != "${bridge}" masquerade
            }
          '';
        };
      };
      # DHCP and DNS are all the host's firewall lets the machines ask it.
      firewall.interfaces.${bridge} = {
        allowedUDPPorts = [
          53
          67
        ];
        allowedTCPPorts = [ 53 ];
      };
    };

    # NetworkManager makes no connection of its own on them.
    networking.networkmanager.unmanaged = map (name: "interface-name:${name}") (lib.attrNames cfg);

    systemd.services = lib.mapAttrs' (
      name: network: lib.nameValuePair "losos-bridge-${name}" (unit name network)
    ) cfg;
  };
}
