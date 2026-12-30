# A host with the network machine's and sys-vpn's modules, for vpn.nix and
# tunnel-guard.nix. Neither machine boots: a guest inside a guest has no KVM
# (emulated-guests.nix), and what the tests ask is the host's units and
# losos-netd's rules. Each test puts a stand-in where the machine would be.
{ lib, pkgs, ... }:

{
  imports = [
    ./emulated-guests.nix
    ./sys-net-stand-in.nix
    ../modules/network.nix
    ../modules/adblock.nix
    ../modules/hypervisor.nix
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

  # sys-vpn: slow to go, as a machine is, and one the test can break.
  systemd.services.losos-service-machine-sys-vpn.serviceConfig = lib.mkForce {
    Type = "oneshot";
    RemainAfterExit = true;
    ExecStart = "${pkgs.coreutils}/bin/test ! -e /var/lib/sys-vpn-is-broken";
    ExecStop = "${pkgs.coreutils}/bin/sleep 3";
  };

  virtualisation.memorySize = 2048;
}
