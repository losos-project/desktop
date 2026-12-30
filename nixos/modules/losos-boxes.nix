# LosOS boxes, the home servers of the LosOS project, from this desktop
# (docs/losos-boxes.md): `losos`, the boxes' own terminal client, which
# manages one with the panes of its admin pages and needs no SSH, and
# losos-boxes, which finds the boxes on the local network and offers each
# one in the palette and the app list.
#
# Both run in the LosOS boxes machine (nixos/guest/boxes.nix),
# which this module adds to machines.nix's templates, and not on the host: the
# machine is the one place that talks to boxes, and the host only lends it
# its resolved, which does the mDNS a machine behind libvirt's NAT cannot.
#
# The host makes the machine, `boxes`, at the first boot, and starts it the
# first time a box answers on one of its networks (`losos-boxes wake`), or at
# later boots when the machine has a remembered box reachable through its
# edge. It keeps the machine's keyring password, which the machine asks the
# relay for at every boot, so nobody is asked for one.
{ lib, pkgs, ... }:

let
  # The LosOS boxes machine the host makes, and the name it has on the
  # desktop: "mattbox in boxes".
  boxesMachine = "boxes";
in
{
  losos.machines.guests.losos-boxes = ../guest/boxes.nix;

  # Made once, as machines.nix makes every machine the system needs; one
  # its owner removed in the Machines app is not made again.
  losos.machines.system.${boxesMachine} = {
    template = "losos-boxes";
    label = "green";
    # It browses, routes and runs a terminal; Danube at most.
    memory = 1536;
  };

  # The LosOS boxes machine's way to this host's resolved, and to the
  # other machines (`losos-boxes relay`), for a machine libvirt has as
  # made from the losos-boxes template; any other machine is refused.
  # On vsock port 7351 it is let through to resolved's Varlink socket:
  # lookups only, which change nothing on the host. On port 7352 it
  # names the boxes it found, and the relay writes those names at its
  # address into a hosts file of HOSTS_DIR, below, so the other machines'
  # connections to a box go to it. On port 7353 it is handed its
  # keyring's password, made the first time and kept in the relay's state
  # directory, which only the relay's user reads. On port 7354 it reports
  # whether it has a box reachable through its edge, so the host can start
  # it at boot without waiting for LAN discovery.
  systemd.services.losos-boxes-relay = {
    description = "Lend the LosOS boxes machine this host's resolved";
    wantedBy = [ "multi-user.target" ];
    after = [
      "libvirtd.service"
      "systemd-resolved.service"
    ];
    serviceConfig = {
      ExecStart = "${lib.getExe pkgs.losos-boxes} relay";
      # libvirt's read-only socket and resolved's Varlink socket are both
      # open to every account, and a vsock port above 1023 needs nothing.
      # A user of its own rather than a dynamic one, as it owns the
      # hosts files, which outlive a restart.
      User = "losos-boxes";
      Group = "losos-boxes";
      Restart = "on-failure";
      ProtectSystem = "strict";
      ReadWritePaths = [ "/run/losos-boxes" ];
      StateDirectory = "losos-boxes";
      StateDirectoryMode = "0700";
      UMask = "0077";
      ProtectHome = true;
      PrivateTmp = true;
      RestrictAddressFamilies = [
        "AF_UNIX"
        "AF_VSOCK"
      ];
    };
  };

  # Starts the LosOS boxes machine on later boots if it has remembered
  # away boxes; otherwise it waits for a box on the host's networks,
  # browsing through the host's resolved as the machine does through the
  # relay. A machine its owner stops stays stopped until the next boot.
  # Root's, as starting a machine takes libvirt's read-write socket; it
  # reads nothing of anyone's.
  systemd.services.losos-boxes-wake = {
    description = "Start the LosOS boxes machine when needed";
    wantedBy = [ "multi-user.target" ];
    after = [
      "losos-system-machines.service"
      "libvirtd.service"
      "systemd-resolved.service"
    ];
    serviceConfig = {
      ExecStart = "${lib.getExe pkgs.losos-boxes} wake ${boxesMachine}";
      # resolved restarting ends a browse; the next run starts over.
      Restart = "on-failure";
      RestartSec = "10s";
      ProtectSystem = "strict";
      ProtectHome = true;
      PrivateTmp = true;
      # libvirt's and resolved's sockets, and a box from before
      # `_losos._tcp`, which is asked over HTTP whether it is one.
      RestrictAddressFamilies = [
        "AF_UNIX"
        "AF_INET"
        "AF_INET6"
      ];
    };
  };

  users.users.losos-boxes = {
    isSystemUser = true;
    group = "losos-boxes";
  };
  users.groups.losos-boxes = { };
  # Made at boot, before the machines' dnsmasq starts and watches it, and
  # kept while the relay restarts.
  systemd.tmpfiles.rules = [
    "d /run/losos-boxes 0755 losos-boxes losos-boxes -"
    "d /run/losos-boxes/hosts 0755 losos-boxes losos-boxes -"
  ];

  # A box's name, answered with the LosOS boxes machine's address before the
  # machines' DNS asks the host's resolver for it (docs/hypervisor.md, "Names
  # on the network").
  losos.machineNames = [ "/run/losos-boxes/hosts" ];
}
