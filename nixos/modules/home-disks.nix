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
#
# A disk that is not there at a start is the other thing left: nobody but the
# person at the PC can bring it back, so the screen has to say so.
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
  # mkfs. The kernel loads it on that mount, and on any PC whose udev finds a
  # btrfs on some disk, to scan it: that reads its superblock, no more.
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

  # Without every disk /home's device never comes, and after 90 seconds the
  # start ends in emergency mode, where root is locked and nothing says why.
  # So say it there, above the prompt. Mounting what is left instead could
  # split the file system: written to alone, it no longer matches the disk
  # that comes back. Starting without /home is no better, since gpt-auto
  # leaves a /home with anything in it alone, the next time as well.
  # It comes once emergency.nix has ended the splash. A dying disk can keep
  # btrfs waiting, and the prompt must come all the same.
  systemd.services.emergency.serviceConfig.ExecStartPre = lib.mkForce (
    lib.mkAfter [
      "-${pkgs.coreutils}/bin/timeout --kill-after=5 30 ${pkgs.coreutils}/bin/env PATH=${
        lib.makeBinPath [ pkgs.btrfs-progs ]
      } ${homeDisks} missing /"
    ]
  );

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
      ExecStart = "${homeDisks} join / /run/repart.d /home";
    };
  };
}
