# Peripherals in machines of their own (docs/peripherals.md), as Qubes
# keeps them out of dom0: the host drives no USB device it does not need
# to be used, and no Bluetooth radio at all.
#
# - sys-usb holds every USB controller the host can spare (keep, below),
#   passed through whole, and says what is plugged into them; sys-usb-online
#   is the same for those with a camera, a radio or the like in them when
#   the PC starts (peripherals-usb.nix).
# - sys-bluetooth runs BlueZ and is given the Bluetooth radio.
# - Network cards go to sys-net and drives, card readers and phones to
#   sys-files, the network and files machines (network-machines.nix).
# - Anything else, a camera, a sound card, a printer, gets a disposable
#   machine made when it is plugged in and destroyed when it is pulled
#   out, from the template units in peripherals-disposables.nix. A sound card's
#   is NixOS with Kicksecure's hardening and a sound server (nixos/guest/sound.nix),
#   which the host's PipeWire plays to through a socket the router makes;
#   a printer's is too, with CUPS (nixos/guest/printer.nix), which the
#   host's CUPS sends jobs to the same way, and a camera's, with ffmpeg
#   (nixos/guest/camera.nix), which the host makes a camera of that apps
#   open, streaming only while one does.
# - Keyboards, pointers, game pads and security keys stay on the host,
#   with the controller of the disk it booted from.
#
# losos-peripherals' router (src/losos-peripherals) decides and moves each
# device. Every other one of these machines is BusyBox and that program on
# the host's own kernel (busybox-guests.nix). All are hidden from the Machines app, and
# lazy: none runs before a device needs it, and sys-usb stops a minute
# after its last device is gone; only sys-usb-online stays. Settings'
# Bluetooth page keeps working through the host's bluetoothctl, which is the
# router's.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  peripherals = lib.getExe pkgs.losos-peripherals;
in
{
  imports = [
    ./peripherals-usb.nix
    ./peripherals-router.nix
    ./peripherals-disposables.nix
    ./peripherals-bluetooth.nix
    ./peripherals-printers.nix
    ./avahi.nix
    ./peripherals-sound.nix
    ./peripherals-cameras.nix
  ];

  losos.busyboxGuests = {
    disposable = {
      init = "${peripherals} receiver";
      packages = [ pkgs.losos-peripherals ];
      modules = [
        "vhci_hcd"
        "virtio_balloon"
      ];
      # A device's driver and firmware, whichever it is, from the host's
      # (busybox-host-kernel.nix).
      hostKernelTree = true;
    };
  };

  # For devices the host keeps that sys-usb holds: they come to the host's
  # virtual controller over USB/IP. v4l2loopback for the cameras
  # (peripherals-cameras.nix).
  boot.kernelModules = [
    "vhci_hcd"
    "v4l2loopback"
  ];
  boot.extraModulePackages = [
    config.boot.kernelPackages.v4l2loopback
    # For sys-usb above all, which runs on the host's kernel and modules.
    (config.boot.kernelPackages.callPackage ../pkgs/usbip-modules.nix { })
  ];
  boot.extraModprobeConfig = "options v4l2loopback devices=0";

  # Settings' Bluetooth page runs bluetoothctl, which is the router's here
  # and BlueZ's in sys-bluetooth. The host's BlueZ stays installed and
  # never starts: it starts only where /sys/class/bluetooth exists, and no
  # radio is ever the host's.
  environment.systemPackages = [
    (lib.hiPrio (
      pkgs.writeShellScriptBin "bluetoothctl" ''
        exec ${peripherals} bluetoothctl "$@"
      ''
    ))
  ];
}
