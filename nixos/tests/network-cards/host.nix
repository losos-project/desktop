# A PC with an IOMMU, whose network card the network machine is given
# (../network-cards.nix, ../network-printers.nix), and a port for a second one.
#
# The cards are Intel's, as QEMU emulates them. Its own virtio ones write to
# memory past the IOMMU, so they are of no use to a machine inside.
{ lib, pkgs, ... }:

{
  imports = [
    ../emulated-guests.nix
    ../../modules/network.nix
    ../../modules/adblock.nix
    ../../modules/hypervisor.nix
    ../../modules/service-machines.nix
    ../../modules/busybox-guests.nix
    ../../modules/busybox-host-kernel.nix
    ../../modules/passthrough.nix
    ../../modules/vm-call.nix
    ../../modules/network-machine.nix
  ];
  # As ../service-machines.nix has it: nothing here draws.
  nixpkgs.overlays = [
    (
      final: prev:
      removeAttrs (import ../../pkgs final prev) [
        "gtk3"
        "gtk4"
        "qt5"
        "qt6"
      ]
    )
  ];

  losos.adblock.lists = lib.mkForce [ ];

  boot.kernelParams = [
    "intel_iommu=on"
    "iommu=pt"
  ];
  # As on a PC, so that no card has a name the machine's has too.
  networking.usePredictableInterfaceNames = lib.mkForce true;

  # The person who opens Settings.
  users.users.alice = {
    isNormalUser = true;
    extraGroups = [ "networkmanager" ];
  };

  virtualisation = {
    cores = 4;
    memorySize = 3072;
    diskSize = 4096;
    # The driver's own cards are virtio.
    vlans = [ ];
    qemu.networkingOptions = lib.mkForce [ ];
    qemu.options = [
      "-machine q35,kernel-irqchip=split"
      "-device intel-iommu,intremap=on,caching-mode=on"
      "-device pcie-root-port,id=first,chassis=1,slot=1"
      "-device pcie-root-port,id=second,chassis=2,slot=2"
      ''-netdev vde,id=first,sock="$QEMU_VDE_SOCKET_1"''
      ''-netdev vde,id=second,sock="$QEMU_VDE_SOCKET_1"''
      "-device e1000e,netdev=first,bus=first,mac=52:54:00:aa:00:01"
    ];
  };
  environment.systemPackages = [ pkgs.curl ];
}
