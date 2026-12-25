# The network machine, sys-net (docs/network-machine.md): the PC's network
# cards in a service machine of their own, as Qubes keeps them in sys-net,
# and the host on the internet only through it. The machine is BusyBox and
# losos-netd on the host's kernel (busybox-guests.nix), nothing else that
# could be updated, logged in to or persisted in: the code that parses what
# arrives from a network (the cards' drivers and firmware, Wi-Fi's
# handshakes, DHCP) runs there and not on the host. What it does for
# whatever comes in from the host:
#
#  - answers DNS, through losos-adblock's forwarder, so ad blocking happens
#    there for the host and every machine (docs/adblock.md);
#  - routes everything else out through its cards, behind its own address;
#  - in schizo mode, routes it all to the Tor gateway instead and lets
#    nothing out but Tor (docs/schizo-mode.md).
#
# The host's half:
#
#  - the cards, every Ethernet and Wi-Fi card whose IOMMU group can be
#    fenced off, bound to vfio-pci before NetworkManager starts and handed
#    to the machine (passthrough.nix), which loads their drivers and
#    firmware from the host's own (busybox-host-kernel.nix);
#  - the host's link to it, losos-up0, a bridge NetworkManager keeps up
#    with the host's address and the machine as its router, so every app
#    that asks NetworkManager whether it is online is told it is; the other
#    machines' traffic leaves the host the same way, through libvirt's NAT;
#  - DNS: resolved asks the machine, where the ad blocker's forwarder
#    answers (adblock.nix leaves the host's own off);
#  - `nmcli`, which on the host is the machine's (losos-vm-call), answered
#    there by losos-netd in NetworkManager's place, so Settings' Network
#    pages, Danube's captive portal watch and a terminal work on the cards
#    where they are;
#  - schizo mode: plugging the machine into the Tor gateway's networks and
#    telling it the mode (schizo-hold.nix; schizo.nix runs the gateway).
#
# The machine stays out of the Machines app (service-machines.nix): it is
# the OS's, not a person's to start, stop or delete.
#
# This is the machine. What losos-netd reads there, and the host's links, DNS,
# calls and schizo mode, are the network-machine-*.nix beside it.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.losos.machines.network;
  addresses = import ./network-addresses.nix;
  inherit (addresses)
    name
    share
    up
    wan
    ;

  # The machine's side of what the host shares: the ad blocker's compiled
  # list and the host's word on the mode and its servers.
  hostShare = "/var/lib/losos-host";
  inherit (config.environment) etc;
  encryptedDns = etc ? "losos-adblock/encrypted-dns";

  netdConfig = import ./network-machine-netd.nix { inherit pkgs hostShare; };
in
{
  imports = [
    ./network-machine-links.nix
    ./network-machine-dns.nix
    ./network-machine-calls.nix
    ./network-machine-schizo.nix
    ./schizo-hold.nix
  ];

  options.losos.machines.network.enable = lib.mkOption {
    type = lib.types.bool;
    default = true;
    description = ''
      Whether the PC's network cards and NetworkManager run in the network
      machine rather than on the host, with every connection the host and
      its machines make going through it.
    '';
  };

  config = lib.mkIf cfg.enable {
    losos.busyboxGuests.${name} = {
      init = "${lib.getExe pkgs.losos-netd} init";
      hostKernelTree = true;
      packages = [
        pkgs.losos-netd
        pkgs.losos-vm-call
        pkgs.losos-adblock
        pkgs.wpa_supplicant
        pkgs.nftables
        # BusyBox's ip has no policy routing, which schizo mode and the
        # edge's tunnel use.
        pkgs.iproute2
        # The edge's tunnel (edge-exit.nix): its key and its peer.
        pkgs.wireguard-tools
        # USB network cards from sys-usb, over USB/IP (peripherals.nix).
        pkgs.losos-peripherals
      ];
      # The rest load from the host's tree as they are needed.
      modules = [
        "virtio_net"
        "virtio_blk"
        "virtio_balloon"
        "ext4"
        "vhci_hcd"
      ];
      shares = [
        # The ad blocker's compiled list, which the host keeps fetching
        # and compiling (it compiles the browser's half from the same
        # lists).
        {
          source = "/var/lib/losos-adblock";
          target = "/var/lib/losos-adblock";
          tag = "adblock";
        }
        {
          source = share;
          target = hostShare;
          tag = "host";
        }
      ];
      files."/etc/losos-netd.conf" = netdConfig;
      # This machine's own lookups, the edge's names among them, go to its
      # forwarder like the host's: through Tor in schizo mode, through the
      # edge's tunnel once it is up.
      files."/etc/resolv.conf" = pkgs.writeText "resolv.conf" ''
        nameserver ${up.machine}
      '';
      # The forwarder's encrypted DNS (adblock.nix, docs/adblock.md): the
      # image's servers and default mode, which the person's choice in the
      # adblock share replaces, and the CA bundle its verifier reads to
      # check them. Only with an ad blocker that has them.
      files."/etc/losos-adblock/encrypted-dns" =
        lib.mkIf encryptedDns
          etc."losos-adblock/encrypted-dns".source;
      files."/etc/losos-adblock/encrypted-dns-default" =
        lib.mkIf encryptedDns
          etc."losos-adblock/encrypted-dns-default".source;
      files."/etc/ssl/certs/ca-certificates.crt" =
        lib.mkIf encryptedDns "${pkgs.cacert}/etc/ssl/certs/ca-bundle.crt";
      kicksecure.sysctl = {
        # The host checks the machine is up by pinging it, as the stress
        # test does; nothing past the host can reach it to ping.
        "net.ipv4.icmp_echo_ignore_all" = 0;
        # Loose, not strict: strict drops the multicast replies the LAN's
        # edges answer a DNS-SD browse with, and the machine routes for
        # the host over a second interface.
        "net.ipv4.conf.all.rp_filter" = 2;
        "net.ipv4.conf.default.rp_filter" = 2;
      };
    };

    losos.serviceMachines.${name} = {
      busybox = name;
      title = "The network machine";
      # The host has no other way out.
      whenStopped = "restart";
      memory = 256;
      # The saved networks: a few KiB, in a disk made the first time the
      # machine starts and laid out the first time it mounts it.
      stateSize = "16M";
      inherit (addresses) cid;
      # A USB network card, handed to it while it runs.
      xhci = true;
      interfaces = [
        {
          network = up.libvirt;
          inherit (up) mac;
        }
        {
          network = wan.libvirt;
          inherit (wan) mac;
        }
      ];
      passthrough.pciClasses = [
        "0x0200"
        "0x0280"
      ];
    };

    # Before NetworkManager, so the host never brings a card up that is
    # about to leave.
    systemd.services."losos-passthrough-${name}".before = [
      "NetworkManager.service"
      "network-pre.target"
    ];

    systemd.services."losos-service-machine-${name}" = {
      wantedBy = [ "multi-user.target" ];
      requires = [ "losos-network-links.service" ];
      after = [ "losos-network-links.service" ];
    };
  };
}
