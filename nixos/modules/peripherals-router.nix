# losos-peripherals' router on the host (peripherals.nix): it moves each USB
# device into the machine that drives it, and makes the disposable machines
# from their definitions.
{
  config,
  lib,
  pkgs,
  modulesPath,
  ...
}:

let
  peripherals = lib.getExe pkgs.losos-peripherals;
  disposables = import ./peripherals-disposables.nix {
    inherit
      config
      lib
      pkgs
      modulesPath
      ;
  };

  # A socket on the host for a port of a machine's, and whose program may
  # use it: root's, a service's, or that of whoever is in front (bridge.rs).
  bridge = name: port: user: {
    dir = "/run/losos-peripherals/${name}";
    inherit port user;
  };

  # The router's view of the machines: the units that start them, their
  # vsock addresses, and where Bluetooth's state is kept.
  routerConfig = pkgs.writeText "losos-peripherals.json" (
    builtins.toJSON {
      usb = {
        name = "sys-usb";
        cid = 4110;
        unit = "losos-service-machine-sys-usb.service";
        devices = "/run/losos-service-machines/sys-usb/devices";
      };
      network = {
        name = "sys-net";
        cid = 4100;
        unit = "losos-service-machine-sys-net.service";
      };
      storage = {
        name = "sys-files";
        cid = 4101;
        unit = "losos-service-machine-sys-files.service";
      };
      bluetooth = {
        name = "sys-bluetooth";
        cid = 4111;
        unit = "losos-service-machine-sys-bluetooth.service";
      };
      inherit (disposables) disposable;
      disposables.audio = {
        template = disposables.sound;
        bridges = [ (bridge "sound" 3244 "person") ];
      };
      disposables.printer = {
        template = disposables.printer;
        bridges = [ (bridge "printer" 3245 { service = "cups"; }) ];
      };
      disposables.camera = {
        template = disposables.camera;
        bridges = [ (bridge "camera" 3246 "root") ];
      };
      disposable_cids = [
        4120
        4199
      ];
      state = "/var/lib/losos-peripherals";
      control = "/run/losos-peripherals/control";
    }
  );
in
{
  systemd.services.losos-peripherals = {
    description = "Move USB devices into the machines that drive them";
    wantedBy = [ "multi-user.target" ];
    requires = [ "libvirtd.service" ];
    after = [
      "libvirtd.service"
      "libvirt-defaults.service"
      "losos-passthrough-sys-usb.service"
      # What it adds to /home stays the host's (home-disks.nix).
      "losos-home-disks.service"
    ];
    path = [
      pkgs.kmod
      config.systemd.package
    ];
    serviceConfig = {
      ExecStart = "${peripherals} serve --config ${routerConfig}";
      # The router has the kernel use no new USB device before it allows it.
      # With no router to ask, a keyboard plugged in must still work.
      ExecStopPost = pkgs.writeShellScript "losos-peripherals-allow-usb" ''
        for default in /sys/module/usbcore/parameters/authorized_default \
          /sys/bus/usb/devices/usb*/authorized_default; do
          echo 1 > "$default"
        done
      '';
      Restart = "always";
      RestartSec = 1;
      StateDirectory = "losos-peripherals";
      # QEMU, as libvirt's own user, goes through it to the pairings
      # (peripherals-bluetooth.nix).
      StateDirectoryMode = "0711";
    };
  };
}
