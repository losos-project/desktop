# The Bluetooth machine, sys-bluetooth (peripherals.nix): BlueZ and the bus
# that it needs, with the radio that the router gives it.
{ lib, pkgs, ... }:

let
  peripherals = lib.getExe pkgs.losos-peripherals;

  # The system bus BlueZ needs, and nothing else on it.
  busConfig = pkgs.writeText "system.conf" ''
    <!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
     "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
    <busconfig>
      <type>system</type>
      <listen>unix:path=/run/dbus/system_bus_socket</listen>
      <auth>EXTERNAL</auth>
      <policy context="default">
        <allow user="*"/>
        <allow own="*"/>
        <allow send_type="method_call"/>
        <allow send_type="signal"/>
        <allow send_type="method_return"/>
        <allow send_type="error"/>
        <allow receive_type="method_call"/>
        <allow receive_type="signal"/>
        <allow receive_type="method_return"/>
        <allow receive_type="error"/>
      </policy>
    </busconfig>
  '';

  bluetoothd = pkgs.runCommand "bluetoothd-bin" { } ''
    mkdir -p $out/bin
    ln -s ${pkgs.bluez}/libexec/bluetooth/bluetoothd $out/bin/bluetoothd
  '';

  # D-Bus wants a machine ID; a new one each boot, as the machine is.
  busSetup = pkgs.writeScript "bus-setup" ''
    #!${pkgs.busybox}/bin/sh
    mkdir -p /run/dbus /var/lib
    ${pkgs.dbus}/bin/dbus-uuidgen --ensure=/etc/machine-id
  '';

  # sys-bluetooth's pairings, kept on the host across its starts.
  pairings = "/var/lib/losos-peripherals/bluetooth";
in
{
  losos.busyboxGuests.sys-bluetooth = {
    init = "${peripherals} bluetooth-machine --bus-config /etc/dbus-system.conf";
    packages = [
      pkgs.losos-peripherals
      pkgs.bluez
      pkgs.dbus
      bluetoothd
    ];
    modules = [
      "vhci_hcd"
      "btusb"
      "virtio_balloon"
    ];
    # Any radio's driver and firmware, from the host's
    # (busybox-host-kernel.nix).
    hostKernelTree = true;
    shares = [
      {
        # Pairings, kept on the host across starts.
        source = pairings;
        target = "/var/lib/bluetooth";
        tag = "bluetooth";
        writable = true;
      }
    ];
    files = {
      "/etc/dbus-system.conf" = busConfig;
      "/etc/init.d/10-bus" = busSetup;
    };
  };

  losos.serviceMachines.sys-bluetooth = {
    busybox = "sys-bluetooth";
    title = "The Bluetooth machine";
    # As the USB machines have (peripherals-usb.nix).
    memory = 160;
    # Its pairings are on the host as soon as they are written.
    asksToStop = false;
    cid = 4111;
    # For a radio on one of the host's own ports.
    xhci = true;
  };

  # QEMU writes sys-bluetooth's pairings here, as the machine's user. `Z` for
  # those a version that ran it as another user left as theirs.
  systemd.tmpfiles.rules = [
    "d ${pairings} 0700 losos-vm-sys-bluetooth losos-vm-sys-bluetooth -"
    "Z ${pairings} - losos-vm-sys-bluetooth losos-vm-sys-bluetooth -"
  ];
}
