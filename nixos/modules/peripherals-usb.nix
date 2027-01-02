# The machines that hold the PC's USB controllers (peripherals.nix).
#
# - sys-usb-online has the controllers that had a device other than a drive
#   plugged in when the PC started: a laptop's camera and radio, a headset, a
#   network card. It runs for as long as the PC does, and a stick plugged
#   in elsewhere can't take it down. With no such controller it never starts.
# - sys-usb has the others, runs while something is plugged into one, and
#   stops a minute after. They are the host's while it is stopped, with the
#   router holding every port.
#
# A controller goes whole, so what shares one shares its machine.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  peripherals = lib.getExe pkgs.losos-peripherals;

  machine = {
    busybox = "sys-usb";
    # The kernel reads a certificate for every module the OS installs as it
    # starts, 7,500 of them, and runs out of memory with 128. A machine with a
    # controller holds all of this, used or not.
    memory = 160;
    asksToStop = false;
    # USB controllers: UHCI, OHCI, EHCI and xHCI, and USB4's.
    passthrough.pciClasses = [ "0x0c03" ];
  };
in
{
  # Both are this. Host controllers' drivers and usbip-host, and no class
  # driver: what is plugged in is enumerated here and goes on as it is.
  losos.busyboxGuests.sys-usb = {
    init = "${peripherals} usb-machine";
    packages = [ pkgs.losos-peripherals ];
    # Its modules from the host's tree, and an initrd of a few MiB.
    fromHostStore = true;
    modules = [
      "xhci_pci"
      "ehci_pci"
      "ohci_pci"
      "uhci_hcd"
      "usbip_host"
      "virtio_balloon"
    ];
  };

  losos.serviceMachines = {
    sys-usb = lib.recursiveUpdate machine {
      title = "The USB machine";
      cid = 4110;
      # The host's while the machine is stopped, ports held by the router; its
      # unit takes them as it starts.
      passthrough.bindAtBoot = false;
    };
    # Its controllers leave the host at boot, and the router starts it then.
    sys-usb-online = machine // {
      title = "The USB machine that stays on";
      cid = 4112;
    };
  };

  # Which controllers stay and which are sys-usb-online's, worked out before
  # any is passed through, from what is plugged in by then. USB enumerates
  # behind udev's coldplug, so this waits for the device list to stop growing,
  # a second at a time, up to ten.
  systemd.services.losos-peripherals-keep = {
    description = "Decide which USB controllers the host keeps";
    after = [
      "systemd-udev-trigger.service"
      # Mounted, so that its disks are known.
      "home.mount"
    ];
    # Early, as the passthrough units are (passthrough.nix).
    unitConfig.DefaultDependencies = false;
    wantedBy = [ "sysinit.target" ];
    before = [
      "sysinit.target"
    ]
    ++ map (name: "losos-passthrough-${name}.service") (lib.attrNames config.losos.serviceMachines);
    requiredBy = [
      "losos-passthrough-sys-usb.service"
      "losos-passthrough-sys-usb-online.service"
    ];
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
    };
    script = ''
      last=-1
      for _ in 1 2 3 4 5 6 7 8 9 10; do
        now=$(ls /sys/bus/usb/devices | wc -l)
        [ "$now" = "$last" ] && break
        last=$now
        sleep 1
      done
      exec ${peripherals} keep --online /run/losos-passthrough/for/sys-usb-online
    '';
    # kmod says which drivers a device would have.
    path = [
      pkgs.coreutils
      pkgs.kmod
    ];
  };
}
