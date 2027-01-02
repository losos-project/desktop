# What losos-netd in the network machine reads (network-machine.nix): its
# configuration, and the firewall it loads at boot and changes with schizo
# mode. `hostShare` is where the machine sees what the host shares with it.
{
  lib,
  pkgs,
  hostShare,
}:

let
  addresses = import ./network-addresses.nix;
  schizoAddresses = import ./schizo-addresses.nix;
  vpnAddresses = import ./vpn-addresses.nix;
  inherit (addresses)
    up
    wan
    tor
    torext
    vpn
    vpnext
    reached
    ;

  # The firewall, loaded whole at boot (losos-netd's nft-base). Until
  # losos-netd has applied the mode, nothing from the host is forwarded, so
  # a boot in schizo mode never leaks a packet before the mode is known.
  nftBase = pkgs.writeText "sys-net.nft" ''
    flush ruleset
    table inet network {
      chain input {
        type filter hook input priority filter; policy drop;
        iif lo accept
        ct state established,related accept
        meta l4proto icmp accept
        # DHCP's answers on the networks this machine joins.
        udp dport 68 accept
        # mDNS from the host and those networks, which losos-netd reflects
        # between them; never from the gateway's links.
        iifname != { "${wan.link}", "${tor.link}", "${torext.link}", "${vpn.link}", "${vpnext.link}" } udp dport 5353 accept
        # The ad blocker's forwarder, the host's one DNS server, and sys-vpn's
        # for its provider's endpoint, the one name it looks up.
        iifname { "${up.link}", "${vpnext.link}" } ip daddr ${up.machine} meta l4proto { tcp, udp } th dport 53 accept
      }
      chain forward {
        type filter hook forward priority filter; policy drop;
        ct state established,related accept
        jump mode-forward
      }
      chain mode-forward {
        iifname "${up.link}" drop
      }
      chain output {
        type filter hook output priority filter; policy accept;
        jump mode-output
      }
      chain mode-output {
      }
    }

    # Everything leaves behind this machine's address on its way out, the
    # gateway's own connections included; nothing going back to the host
    # is changed. And what the networks may reach of the host's, they reach
    # at this machine's address.
    table ip network-nat {
      chain prerouting {
        type nat hook prerouting priority dstnat;
        iifname != { "lo", "${up.link}", "${tor.link}", "${torext.link}", "${vpn.link}", "${vpnext.link}", "losos-edge" } fib daddr type local ip saddr { ${lib.concatStringsSep ", " reached.from} } tcp dport { ${
          lib.concatMapStringsSep ", " toString reached.ports
        } } dnat to ${up.host}
      }
      chain postrouting {
        type nat hook postrouting priority srcnat;
        oifname != "${up.link}" ip saddr { ${up.network}/${toString up.prefix}, ${schizoAddresses.uplink.network}/${toString schizoAddresses.uplink.prefix}, ${vpnAddresses.uplink.network}/${toString vpnAddresses.uplink.prefix} } masquerade
      }
    }
  '';

  # The two halves schizo mode changes, each a whole replacement of the
  # chains the ruleset above jumps to, applied in one transaction.
  nftOff = pkgs.writeText "sys-net-off.nft" ''
    flush chain inet network mode-forward
    flush chain inet network mode-output
    add rule inet network mode-forward iifname "${up.link}" oifname != { "${tor.link}", "${torext.link}" } accept
    add rule inet network mode-forward iifname "${torext.link}" oifname != { "${up.link}", "${tor.link}" } accept
    add rule inet network mode-forward iifname "${vpnext.link}" oifname != { "${up.link}", "${tor.link}", "${torext.link}", "${vpn.link}" } accept
    add rule inet network mode-forward oifname "${up.link}" ct status dnat accept
  '';
  # Whonix's rule, here: the host's and its machines' connections reach the
  # gateway and nothing else, the gateway's own reach the internet, and
  # this machine sends nothing past its links but DHCP, so no program here
  # leaks around Tor either. Its DNS goes to the gateway (losos-netd).
  nftOn = pkgs.writeText "sys-net-on.nft" ''
    flush chain inet network mode-forward
    flush chain inet network mode-output
    add rule inet network mode-forward iifname "${up.link}" oifname "${tor.link}" accept
    add rule inet network mode-forward iifname "${torext.link}" oifname != { "${up.link}", "${tor.link}" } accept
    add rule inet network mode-forward iifname "${vpnext.link}" oifname != { "${up.link}", "${tor.link}", "${torext.link}", "${vpn.link}" } accept
    add rule inet network mode-output oifname { "lo", "${up.link}", "${tor.link}" } accept
    add rule inet network mode-output oifname { "${torext.link}", "${vpnext.link}" } ct state established,related accept
    add rule inet network mode-output udp dport 67 accept
    add rule inet network mode-output drop
  '';
in
# losos-netd's configuration (src/losos-netd/src/lib.rs, Config): the
# links by their MACs, which it names them by; the gateway; the rules;
# the host's share and the state disk; and what it keeps running: the
# host's calls, and the ad blocker's forwarder where the host sends DNS.
pkgs.writeText "losos-netd.conf" ''
  link up ${up.mac} ${up.link} ${up.machine}/${toString up.prefix}
  link wan ${wan.mac} ${wan.link} ${wan.machine}/${toString wan.prefix} ${wan.host}
  link tor ${tor.mac} ${tor.link} ${schizoAddresses.inside.host}/${toString schizoAddresses.inside.prefix}
  link torext ${torext.mac} ${torext.link} ${schizoAddresses.uplink.host}/${toString schizoAddresses.uplink.prefix}
  link vpn ${vpn.mac} ${vpn.link} ${vpnAddresses.inside.net}/${toString vpnAddresses.inside.prefix}
  link vpnext ${vpnext.mac} ${vpnext.link} ${vpnAddresses.uplink.net}/${toString vpnAddresses.uplink.prefix}
  gateway ${schizoAddresses.inside.gateway}
  vpn-gateway ${vpnAddresses.inside.vpn}
  nft-base ${nftBase}
  nft-on ${nftOn}
  nft-off ${nftOff}
  host ${hostShare}
  state-disk /dev/vda /var/lib/losos-network
  run losos-vm-call serve ${toString addresses.ports.nmcli} losos-netd nmcli
  run losos-vm-call serve ${toString addresses.ports.apply} losos-netd apply
  run losos-vm-call serve ${toString addresses.ports.edgeStatus} losos-netd edge status
  run losos-vm-call serve ${toString addresses.ports.edgeChain} losos-netd edge chain
  run losos-adblock --state /var/lib/losos-adblock serve --listen ${up.machine}:53
  run losos-peripherals receiver
''
