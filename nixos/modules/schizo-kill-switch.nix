# Schizo mode's kill switch (schizo.nix): the firewall that lets nothing leave
# except through Tor, up before the network is.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  addresses = import ./schizo-addresses.nix;
  inherit (addresses) inside uplink;
  inherit (import ./schizo-host.nix { inherit config; }) partOf standalone mark;
  # The network machine's link to the host, and its way out through the cards
  # the host had to keep.
  inherit (import ./network-addresses.nix) up wan;
  netUplink = up.bridge;

  # The kill switch. One table, loaded in one transaction, which replaces
  # itself if it is already there.
  killSwitch = pkgs.writeText "losos-schizo.nft" (if standalone then standaloneRules else netRules);

  # With the network machine, the host reaches everything through that
  # machine, which in schizo mode lets it reach the gateway and nothing else.
  # The host sends nothing out of anything else, such as a card plugged in
  # after boot.
  #
  # Where the IOMMU cannot fence a card off, as in most virtual machines, the
  # host kept it (network-machine-links.nix) and Tor's own connections come
  # back from that machine to leave by it. What comes from the machine's
  # address there is Tor's and nothing else: in schizo mode it forwards
  # only the gateway's. And the card keeps its address by DHCP.
  netRules = ''
    table inet losos-schizo
    delete table inet losos-schizo
    table inet losos-schizo {
      chain output {
        type filter hook output priority filter; policy drop;
        oif lo accept
        oifname "${netUplink}" meta nfproto ipv4 accept
        oifname "virbr*" accept
        oifname "vnet*" accept
        udp sport 68 udp dport 67 accept
      }
      chain input {
        type filter hook input priority filter; policy drop;
        iif lo accept
        iifname "${netUplink}" meta nfproto ipv4 accept
        iifname "virbr*" accept
        iifname "vnet*" accept
        udp sport 67 udp dport 68 accept
      }
      chain forward {
        type filter hook forward priority filter; policy drop;
        iifname "virbr*" oifname "${netUplink}" meta nfproto ipv4 accept
        iifname "vnet*" oifname "${netUplink}" meta nfproto ipv4 accept
        iifname "${netUplink}" oifname "virbr*" ct state established,related accept
        iifname "${netUplink}" oifname "vnet*" ct state established,related accept
        iifname "${wan.bridge}" ip saddr ${wan.machine} oifname != "losos-*" oifname != "virbr*" oifname != "vnet*" accept
        oifname "${wan.bridge}" ip daddr ${wan.machine} ct state established,related accept
      }
    }
  '';

  # Without it, the host routes. "The routing below" is schizo-network.nix's.
  standaloneRules = ''
    table inet losos-schizo
    delete table inet losos-schizo
    table inet losos-schizo {
      # What the host sends. Loopback; whatever is routed to the gateway's
      # inside network, which is everything the routing below sends out;
      # the host's own machines; and DHCP to the network's server, which
      # NetworkManager needs to keep its address and the gateway its way
      # out. Nothing else, so a program that binds to a network card, or a
      # route someone adds, still reaches nothing.
      chain output {
        type filter hook output priority filter; policy drop;
        oif lo accept
        oifname "${inside.bridge}" meta nfproto ipv4 accept
        oifname "virbr*" accept
        oifname "vnet*" accept
        udp sport 68 udp dport 67 accept
      }

      # What reaches the host: the gateway's replies, its machines, and
      # DHCP's answers. Nothing from the network it is on, which is not
      # supposed to know it is there.
      chain input {
        type filter hook input priority filter; policy drop;
        iif lo accept
        iifname "${inside.bridge}" meta nfproto ipv4 accept
        iifname "virbr*" accept
        iifname "vnet*" accept
        udp sport 67 udp dport 68 accept
      }

      # What the host forwards: the gateway's uplink out to the internet and
      # its answers back, and the machines' connections to the gateway and
      # its answers back. Not the machines' connections anywhere else,
      # which `losos-machines` would otherwise let out through its NAT.
      chain forward {
        type filter hook forward priority filter; policy drop;
        iifname "${uplink.bridge}" ip saddr ${uplink.gateway} oifname != "${inside.bridge}" oifname != "virbr*" oifname != "vnet*" accept
        oifname "${uplink.bridge}" ip daddr ${uplink.gateway} ct state established,related accept
        iifname "virbr*" oifname "${inside.bridge}" meta nfproto ipv4 accept
        iifname "vnet*" oifname "${inside.bridge}" meta nfproto ipv4 accept
        iifname "${inside.bridge}" oifname "virbr*" ct state established,related accept
        iifname "${inside.bridge}" oifname "vnet*" ct state established,related accept
      }

      # The machines' packets, and the gateway's answers to them, take the
      # gateway's routing table below; the host's own take it by coming from
      # loopback. Kept to the mark's own bits, so another user of marks is
      # left its own.
      chain prerouting {
        type filter hook prerouting priority mangle; policy accept;
        iifname "virbr*" meta mark set meta mark | ${mark}
        iifname "vnet*" meta mark set meta mark | ${mark}
        iifname "${inside.bridge}" meta mark set meta mark | ${mark}
      }

      # The gateway's uplink leaves as the host. Whatever reaches the
      # gateway from the machines arrives from the host's own inside
      # address, which is the only one the gateway answers.
      chain postrouting {
        type nat hook postrouting priority srcnat; policy accept;
        ip saddr ${uplink.gateway} oifname != "${uplink.bridge}" masquerade
        oifname "${inside.bridge}" ip saddr != ${inside.host} masquerade
      }
    }
  '';
in
{
  config = {
    # Before the network: on a boot with schizo mode on, nothing leaves
    # between NetworkManager bringing a link up and the gateway starting.
    systemd.services.losos-schizo-kill-switch = lib.recursiveUpdate partOf {
      description = "Schizo mode's kill switch: nothing leaves except through Tor";
      unitConfig.DefaultDependencies = false;
      after = [
        "sysinit.target"
        "nftables.service"
      ];
      wants = [ "network-pre.target" ];
      before = [
        "network-pre.target"
        "shutdown.target"
      ];
      conflicts = [ "shutdown.target" ];
      serviceConfig = {
        Type = "oneshot";
        RemainAfterExit = true;
        ExecStart = "${lib.getExe pkgs.nftables} -f ${killSwitch}";
        ExecStop = "${lib.getExe pkgs.nftables} delete table inet losos-schizo";
      };
    };
  };
}
