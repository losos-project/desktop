# Direct, ephemeral Try LosOS Desktop boot.
#
# The installer ISO carries the desktop's disk, compressed, as `try.squashfs`.
# A Try boot starts the desktop's own kernel and initrd; this unit turns that
# read-only image into a writable block device with a device-mapper snapshot
# whose copy-on-write store lives in tmpfs. The normal repart, dm-verity and
# gpt-auto units then find their disk exactly as they do on an installed
# machine, and nothing on the machine's own disks is touched.
#
# No daemon has to survive the switch into the desktop: loop devices, the
# squashfs mount and the device-mapper target are all in the kernel, so the
# snapshot is still there after the initrd's systemd re-execs as the desktop's
# PID 1.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  attach = pkgs.writeShellApplication {
    name = "losos-try-attach";
    # No runtimeInputs: the initrd's /bin has what the script runs (extraBin
    # below plus the coreutils and udevadm it already carries). A PATH of
    # whole packages would not do, because the initrd only holds the files
    # of a store path that something names, so a util-linux put there for
    # `mount` has no losetup.
    runtimeInputs = [ ];
    text = builtins.readFile ./try-attach.sh;
  };
in
{
  boot = {
    initrd = {
      # The medium's ISO 9660 filesystem, the compressed raw disk, the loop
      # devices that make both into block devices, and dm-snapshot itself.
      # The dm-verity and erofs halves come from image.nix's verityStore.
      availableKernelModules = [
        "iso9660"
        "sr_mod"
        "usb_storage"
        "uas"
      ];
      kernelModules = [
        "squashfs"
        "loop"
        "dm_mod"
        "dm_snapshot"
      ];
      supportedFilesystems.iso9660 = lib.mkDefault true;
      supportedFilesystems.squashfs = lib.mkDefault true;

      systemd = {
        storePaths = [ attach ];

        # Everything losos-try-attach runs that the initrd does not already
        # have: losetup and blockdev for the loop devices and their size, lsblk
        # for the report when the medium or the ESP never appears, dmsetup for
        # the snapshot. mount, truncate, sleep and udevadm are in /bin already.
        extraBin = {
          losetup = lib.getExe' pkgs.util-linux "losetup";
          blockdev = lib.getExe' pkgs.util-linux "blockdev";
          lsblk = lib.getExe' pkgs.util-linux "lsblk";
          dmsetup = lib.getExe' pkgs.lvm2 "dmsetup";
        };

        services.losos-try-attach = {
          description = "Attach the ephemeral Try LosOS Desktop disk";
          wantedBy = [ "initrd.target" ];
          # A unit with default dependencies runs after sysinit.target, which
          # waits for veritysetup.target, which waits for the unit this one has
          # to precede: systemd breaks that cycle by dropping a job, and on
          # one boot it dropped systemd-veritysetup@usr.service, so repart
          # never ran and every boot (Try or not) timed out on
          # /dev/gpt-auto-root. Order it by hand instead.
          unitConfig.DefaultDependencies = false;
          after = [
            "systemd-modules-load.service"
            "systemd-udev-settle.service"
          ];
          # The verity mapping, repart and gpt-auto all have to see the
          # snapshot and its partition nodes.
          before = [
            "systemd-veritysetup@usr.service"
            "initrd-usr-fs.target"
            "systemd-repart.service"
            "initrd-root-fs.target"
          ];
          unitConfig.ConditionKernelCommandLine = "losos.try=1";
          serviceConfig = {
            Type = "oneshot";
            RemainAfterExit = true;
            ExecStart = "${attach}/bin/losos-try-attach";
          };
        };
      };
    };
  };
}
