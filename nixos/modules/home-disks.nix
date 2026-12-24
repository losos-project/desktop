# /home over several disks, for a system installed onto more than one
# (docs/layout.md, "More than one disk").
#
# The installer does the joining (src/losos-installer's spread.rs), and from
# then on the kernel and udev need no help: udev's btrfs rule holds /home's
# device back until every disk of it is there, and gpt-auto mounts it. What is
# left for the OS is the factory reset. repart makes /home again from disk.nix,
# which knows of one disk, so losos-home-disks looks for the others by their
# label, has repart make a btrfs that can take them, and adds them back. On a
# system of one disk both halves find nothing to do.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  homeDisks = lib.getExe pkgs.losos-home-disks;
in
# LosOS's layout spans its drives with LVM instead (storage.nix).
lib.mkIf (!config.losos.storage.stateless) {
  # btrfs-progs, for whoever has to look at such a /home.
  boot.supportedFilesystems.btrfs = true;

  # repart mounts what it formats, so the initrd needs the module as well as
  # mkfs. The kernel loads it on that mount: a PC with one disk never does.
  boot.initrd.availableKernelModules = [ "btrfs" ];

  boot.initrd.systemd = {
    # repart formats by running mkfs.<type> from the initrd's PATH.
    extraBin."mkfs.btrfs" = "${pkgs.btrfs-progs}/bin/mkfs.btrfs";
    storePaths = [ homeDisks ];
    # A list, so it joins disk.nix's losos-swap. "-": without the drop-ins
    # /home is on one disk, which is better than no boot.
    services.systemd-repart.serviceConfig.ExecStartPre = [
      "-${homeDisks} layout /sysusr/usr /run/repart.d"
    ];
  };

  # systemd-growfs fails on a file system over several disks, and such a /home
  # fills its partitions already. repart marks every /home to be grown,
  # whatever GrowFileSystem= says, so the unit has to skip it: the label with
  # a number after it is the one of a /home over several disks.
  systemd.services."systemd-growfs@home" = {
    overrideStrategy = "asDropin";
    unitConfig.ConditionPathExistsGlob = "!/dev/disk/by-partlabel/losos-home+*";
  };

  systemd.services.losos-home-disks = {
    description = "Add this system's other disks to /home";
    wantedBy = [ "multi-user.target" ];
    # Before anything sizes a home by the room there is.
    before = [
      "systemd-homed.service"
      "derisk-setup.service"
    ];
    unitConfig.RequiresMountsFor = "/home";
    path = [ pkgs.btrfs-progs ];
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
      ExecStart = "${homeDisks} join / /home";
    };
  };
}
