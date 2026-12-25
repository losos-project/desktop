# A host with the network machine's and sys-vpn's modules, for vpn.nix and
# tunnel-guard.nix. Neither machine boots: a guest inside a guest has no KVM
# (emulated-guests.nix), and what the tests ask is the host's units and
# losos-netd's rules. Each test puts a stand-in where the machine would be.
{ lib, pkgs, ... }:

{
  imports = [
    ./emulated-guests.nix
    ../modules/network.nix
    ../modules/adblock.nix
    ../modules/libvirt.nix
    ../modules/service-machines.nix
    ../modules/busybox-guests.nix
    ../modules/busybox-host-kernel.nix
    ../modules/passthrough.nix
    ../modules/vm-call.nix
    ../modules/network-machine.nix
    ../modules/vpn.nix
  ];
  # The OS's overlay without its patched GTK and Qt, which nothing here
  # draws with and which would only be built again for the test.
  nixpkgs.overlays = [
    (
      final: prev:
      removeAttrs (import ../pkgs final prev) [
        "gtk3"
        "gtk4"
        "qt5"
        "qt6"
      ]
    )
  ];

  # sys-net as libvirt sees it: a machine with nothing to boot, for its
  # cards to be plugged into.
  systemd.services.losos-service-machine-sys-net = {
    script = lib.mkForce ''
      # What the real one would find in its share as it starts.
      cp /run/losos-net/vpn /run/sys-net-found 2>/dev/null || true
      virsh -q domstate sys-net 2>/dev/null | grep -qx running ||
        virsh -q create ${pkgs.writeText "sys-net.xml" ''
          <domain type='qemu'>
            <name>sys-net</name>
            <memory unit='MiB'>32</memory>
            <os><type arch='x86_64' machine='pc'>hvm</type></os>
            <!-- Without it QEMU plugs nothing into a running machine. -->
            <features><acpi/></features>
          </domain>
        ''}
    '';
    preStop = lib.mkForce "virsh -q destroy sys-net || true";
    path = [ pkgs.gnugrep ];
  };
  systemd.services.losos-service-machine-sys-net-watch.enable = false;

  # sys-vpn: slow to go, as a machine is, and one the test can break.
  systemd.services.losos-service-machine-sys-vpn = {
    script = lib.mkForce "test ! -e /var/lib/sys-vpn-is-broken";
    preStop = lib.mkForce "sleep 3";
  };
  systemd.services.losos-service-machine-sys-vpn-watch.enable = false;

  virtualisation.memorySize = 2048;
}
