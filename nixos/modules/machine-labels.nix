# Machines on libvirt's default network, kept apart by their colour label
# (docs/hypervisor.md, "Labels on the network"). pm puts every machine on
# that one network (libvirt.nix), and libvirt's NAT alone lets each reach
# the host, the LAN and every other machine. Here
#
#  - a red machine, the untrusted one, gets the host's DHCP and DNS and the
#    internet, and not the host's other services, the LAN, LosOS boxes or
#    any other machine;
#  - any other machine reaches the machines with its own label and the
#    LosOS boxes machine, which is how it reaches the boxes
#    (docs/losos-boxes.md), and not the machines with other labels.
#
# losos-machine-labels does it with an nftables table on the bridge itself,
# since machines on one bridge reach each other without the host routing
# anything. libvirt runs it as a hook as each machine starts and stops, and
# it puts the machine's ports into its label's set from the label pm wrote
# into the machine's metadata. A port nothing has named yet is treated as
# red, so the table fails closed.
#
# A label changed while a machine runs applies from its next start: libvirt
# runs no hook for a change of metadata.
{ pkgs, ... }:

{
  # libvirt runs every file in hooks/qemu.d with the machine's name, the
  # operation and its definition on stdin.
  virtualisation.libvirtd.hooks.qemu.losos-machine-labels =
    pkgs.writeShellScript "losos-machine-labels-hook" ''
      exec ${pkgs.losos-machine-labels}/bin/losos-machine-labels hook "$@"
    '';

  # The table, before libvirtd starts a machine marked to start with the
  # host. Its own table rather than one of networking.nftables', which
  # reloading would empty under running machines; `systemctl reload` puts
  # back every running machine's ports.
  systemd.services.losos-machine-labels = {
    description = "Keep libvirt's machines apart by their label";
    requiredBy = [ "libvirtd.service" ];
    before = [ "libvirtd.service" ];
    after = [ "nftables.service" ];
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
      # Hooks and sync share a private lock directory unavailable to sessions.
      RuntimeDirectory = "losos-machine-labels";
      RuntimeDirectoryMode = "0700";
      RuntimeDirectoryPreserve = true;
      ExecStart = "${pkgs.losos-machine-labels}/bin/losos-machine-labels load";
      ExecReload = "${pkgs.losos-machine-labels}/bin/losos-machine-labels sync";
      # No ExecStop: a table taken away would leave every machine unfiltered.
    };
  };

  systemd.paths.losos-machine-labels-leases = {
    wantedBy = [ "multi-user.target" ];
    # No `after = libvirtd.service` here: it closed an ordering cycle
    # paths.target → basic.target → libvirtd-config → this path →
    # libvirtd, which systemd broke by deleting libvirtd-config's job, so
    # libvirtd never started and every machine with it. The path only
    # watches the lease file and starts the service for it, whose own
    # requires are what wait for libvirt.
    pathConfig = {
      # libvirt's record of the leases on virbr0 (src/leases.rs).
      PathChanged = "/var/lib/libvirt/dnsmasq/virbr0.status";
      Unit = "losos-machine-labels-leases.service";
    };
  };

  systemd.services.losos-machine-labels-leases = {
    description = "Bind guest ARP addresses to their libvirt ports";
    # DHCP lease bursts must not exhaust the per-service start limit.
    startLimitIntervalSec = 0;
    wantedBy = [ "multi-user.target" ];
    requires = [
      "libvirt-defaults.service"
      "losos-machine-labels.service"
    ];
    after = [
      "libvirt-defaults.service"
      "losos-machine-labels.service"
      "libvirtd.service"
    ];
    serviceConfig = {
      Type = "oneshot";
      ExecStart = "${pkgs.losos-machine-labels}/bin/losos-machine-labels refresh-arp";
    };
  };
}
