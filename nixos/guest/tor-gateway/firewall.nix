# The Tor gateway's firewall (../tor-gateway.nix), as Whonix's: what the
# inside sends goes through Tor or nowhere.
{ config, ... }:

let
  addresses = import ../../modules/schizo-addresses.nix;
  tor = config.ids.uids.tor;
  inherit (addresses) ports;
  # Where Tor's DNSPort puts the onions it is asked for.
  virtualAddresses = config.services.tor.settings.VirtualAddrNetworkIPv4;
in
{
  networking = {
    # The rules below instead of NixOS's firewall, which knows only input.
    firewall.enable = false;
    nftables = {
      enable = true;
      # Whonix's gateway firewall, in nftables. Only Tor's own user may send
      # anything out of the uplink, so no program here can talk to the
      # internet past Tor; the inside reaches Tor's ports and nothing else;
      # nothing is forwarded at all. IPv6 has no address to come from, and
      # these tables drop it besides.
      ruleset = ''
        table inet gateway {
          chain input {
            type filter hook input priority filter; policy drop;
            iif lo accept
            ct state established,related accept
            iifname "inside" ip daddr ${addresses.inside.gateway} tcp dport { ${toString addresses.ports.trans}, ${toString addresses.ports.socks}, ${toString ports.edge} } accept
            iifname "inside" ip daddr ${addresses.inside.gateway} udp dport ${toString addresses.ports.dns} accept
          }
          chain forward {
            type filter hook forward priority filter; policy drop;
          }
          chain output {
            type filter hook output priority filter; policy drop;
            oif lo accept
            oifname "inside" ct state established,related accept
            oifname "uplink" meta skuid ${toString tor} accept
          }
        }

        table ip gateway-nat {
          # Empty, or one rule that sends TCP to losos-edge-chain while an
          # edge is set; losos-edge-select fills it.
          chain edge {
          }
          chain prerouting {
            type nat hook prerouting priority dstnat;
            # DNS to any address, the gateway's included, goes to Tor's
            # DNSPort, which answers UDP only; every TCP connection that is
            # not for the gateway itself goes to its TransPort, which reads
            # where it was going from the connection and opens it through
            # Tor, or to the edge chain while an edge is set. An onion,
            # whose address Tor's DNSPort handed out, is Tor's alone and
            # never goes to the edge. Other UDP has nowhere to go and is
            # dropped.
            iifname "inside" udp dport 53 redirect to :${toString addresses.ports.dns}
            iifname "inside" ip daddr ${virtualAddresses} meta l4proto tcp redirect to :${toString addresses.ports.trans}
            iifname "inside" ip daddr != ${addresses.inside.gateway} meta l4proto tcp jump edge
            iifname "inside" ip daddr != ${addresses.inside.gateway} meta l4proto tcp redirect to :${toString addresses.ports.trans}
          }
        }
      '';
    };
  };
}
