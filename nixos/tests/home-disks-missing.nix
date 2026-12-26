# A disk of a /home over two that is not there (modules/home-disks.nix,
# docs/layout.md): the screen names the ones that are, the disk is taken when
# it comes back, and a factory reset without it leaves it room to return.
#
# home-disks.nix starts the image itself. This machine only borrows the
# module: root and /home on a disk repart lays out as disk.nix does, with
# systemd's own gpt-auto mounting /home, and the store from the host.
{
  name = "losos-desktop-home-disks-missing";

  # For the overlay below, which the framework's shared package set refuses.
  node.pkgsReadOnly = false;

  nodes.machine =
    { lib, pkgs, ... }:
    let
      # What 90-image-dissect.rules does for gpt-auto's root: no link to it
      # until a factory reset has made it again. On two lines, because udev
      # looks at a line's matches before its imports.
      root = ''
        SUBSYSTEM=="block", ENV{ID_PART_ENTRY_NAME}=="root-x86-64", IMPORT{builtin}="factory_reset status"
        SUBSYSTEM=="block", ENV{ID_PART_ENTRY_NAME}=="root-x86-64", ENV{ID_FACTORY_RESET}!="on", SYMLINK+="test-root"
      '';
    in
    {
      imports = [
        ../modules/home-disks.nix
        ../modules/emergency.nix
      ];
      options.losos.storage.stateless = lib.mkEnableOption "LosOS's layout";

      config = {
        nixpkgs.overlays = [ (import ../pkgs) ];

        virtualisation = {
          cores = 2;
          diskImage = null;
          emptyDiskImages = [ 6000 ];
          fileSystems."/" = lib.mkForce {
            device = "/dev/test-root";
            fsType = "ext4";
          };
        };

        # The splash, which has to be off the screen before the message is on.
        boot.plymouth.enable = true;
        boot.kernelParams = [ "plymouth.ignore-serial-consoles" ];

        # The image's kernel (base.nix). The channel's 6.18 cannot mount btrfs
        # with only the module home-disks.nix puts in the initrd.
        boot.kernelPackages = pkgs.linuxPackages_latest;

        services.udev.extraRules = root;
        boot.initrd = {
          services.udev.rules = root;
          supportedFilesystems.ext4 = true;
          kernelModules = [
            "vfat"
            "nls_cp437"
            "nls_iso8859-1"
          ];
          systemd.extraBin."mkfs.vfat" = "${pkgs.dosfstools}/bin/mkfs.vfat";
          systemd.repart = {
            enable = true;
            device = "/dev/vda";
            empty = "allow";
            extraArgs = [ "--definitions=/run/repart.d" ];
          };
          # The module finds the system disk by /usr, which is the ESP here.
          systemd.services.systemd-repart.serviceConfig.ExecStartPre = lib.mkBefore [
            "-/bin/sh -c 'mkdir -p /sysusr/usr /run/repart.d; mount -t vfat -o ro /dev/vda1 /sysusr/usr'"
          ];
        };
        systemd.repart.partitions = {
          "10-esp" = {
            Type = "esp";
            Format = "vfat";
            SizeMinBytes = "100M";
            SizeMaxBytes = "100M";
          };
          "30-root" = {
            Type = "root";
            Format = "ext4";
            FactoryReset = true;
            SizeMinBytes = "512M";
            Weight = 250;
          };
          "40-home" = {
            Type = "home";
            Format = "ext4";
            FactoryReset = true;
            SizeMinBytes = "1G";
            Weight = 1000;
          };
        };

        # Root is locked and /home is waited for as long as in the image. The
        # test's own shell is there in emergency mode too.
        users.allowNoPasswordLogin = true;
        users.users.root.hashedPasswordFile = lib.mkForce null;
        systemd.settings.Manager.DefaultDeviceTimeoutSec = lib.mkForce 90;
        systemd.services.backdoor = {
          wantedBy = lib.mkForce [
            "local-fs-pre.target"
            "multi-user.target"
          ];
          unitConfig.DefaultDependencies = false;
          unitConfig.IgnoreOnIsolate = true;
        };
      };
    };

  testScript =
    { nodes, ... }:
    ''
      import os
      import subprocess
      import tempfile

      other = tempfile.NamedTemporaryFile()
      subprocess.run([
          "${nodes.machine.virtualisation.qemu.package}/bin/qemu-img",
          "create", "-f", "qcow2", other.name, "3G",
      ], check=True)
      drive = f"file={other.name},format=qcow2,if=none,id=other"


      def start(there, parameters=""):
          """Starts the PC with its other disk, or without."""
          disk = f"-drive {drive} -device virtio-blk-pci,drive=other"
          os.environ["QEMU_OPTS"] = disk if there else ""
          os.environ["QEMU_KERNEL_PARAMS"] = parameters
          machine.start()


      def screen():
          return machine.succeed("tr '\\0' ' ' < /dev/vcs1")


      with subtest("a /home over two disks"):
          start(there=True)
          machine.wait_for_unit("multi-user.target")
          machine.succeed(
              "esp=$(lsblk --noheadings --output PARTUUID /dev/vda1);"
              " printf 'label: gpt\\nname=losos-home-%s\\n' ''${esp:0:23} | sfdisk --quiet /dev/vdb"
          )
          # A /home that does not count the disk would not take it.
          machine.succeed("sfdisk --no-tell-kernel --part-label /dev/vda 3 losos-home+1")
          machine.shutdown()
          start(there=True, parameters="systemd.factory_reset=1")
          machine.wait_for_unit("multi-user.target")
          machine.succeed("ls /sys/fs/btrfs/*/devices | grep -qx vdb1")
          machine.succeed("echo kept > /home/file")
          machine.shutdown()

      with subtest("without the other disk, the screen says so"):
          start(there=False)
          machine.wait_until_succeeds("systemctl is-active emergency.service")
          machine.wait_until_succeeds("grep -q 'A DISK IS MISSING' /dev/vcs1")
          assert "over 2 disks, and only 1 can be found" in screen(), screen()
          machine.fail("findmnt /home")

      with subtest("connected, it is taken at the next Enter"):
          machine.send_monitor_command(f"drive_add 0 {drive}")
          machine.send_monitor_command("device_add usb-storage,drive=other")
          machine.wait_until_succeeds("test -e /dev/sda1")
          machine.send_key("ret")
          machine.wait_until_succeeds("systemctl is-active multi-user.target")
          machine.succeed("grep -qx kept /home/file")
          machine.shutdown()

      with subtest("a disk that misses a factory reset comes back empty"):
          start(there=False, parameters="systemd.factory_reset=1")
          machine.wait_for_unit("multi-user.target")
          machine.succeed("findmnt --types btrfs /home && echo new > /home/new")
          machine.shutdown()
          start(there=True)
          machine.wait_for_unit("multi-user.target")
          machine.succeed("ls /sys/fs/btrfs/*/devices | grep -qx vdb1")
          machine.succeed("test ! -e /home/file && grep -qx new /home/new")
          machine.fail("systemctl is-failed losos-home-disks.service")
    '';
}
