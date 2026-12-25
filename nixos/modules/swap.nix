# Swap, from the partition losos-swap describes to systemd-repart (disk.nix),
# on a disk that has room for one, and which disks are the system's.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  # The swap partition on the disk root was mounted from.
  swapLink = "/dev/disk/by-loader/swap";

  # Names each disk, without /dev/, that holds the mounted root, or /persist
  # under a tmpfs root (losos.storage.stateless, which can span several).
  rootDisks = pkgs.writeScript "losos-root-disks" ''
    #!${pkgs.runtimeShell}
    PATH=${lib.makeBinPath [ pkgs.util-linux ]}
    root=$(findmnt --noheadings --output SOURCE --nofsroot /persist || findmnt --noheadings --output SOURCE --nofsroot /) || exit 1
    lsblk --inverse --list --noheadings --output TYPE,NAME "$root" |
      while read -r type name; do
        [ "$type" != disk ] || echo "$name"
      done
  '';

  # Succeeds when the disk $1 is one of them. udev runs it from the main system's
  # coldplug, after the initrd mounted both, so it never asks before they
  # are known.
  besideRoot = pkgs.writeScript "losos-beside-root" ''
    #!${pkgs.runtimeShell}
    for disk in $(${rootDisks}); do
      [ "$disk" != "$1" ] || exit 0
    done
    exit 1
  '';

  # A disk without room for swap has no swap partition. nofail keeps that from
  # failing a boot, but swap.target and all that comes after it still waited
  # 90 seconds for the partition, on every start. So on such a disk this masks
  # the two units that ask for it, before systemd plans the boot. partx reads
  # the partition table itself: udev has not run yet, and the kernel does not
  # know the names of partitions repart has just made.
  noSwapGenerator = pkgs.writeShellScript "losos-no-swap-generator" ''
    PATH=${
      lib.makeBinPath [
        pkgs.coreutils
        pkgs.util-linux
      ]
    }
    # Whatever cannot be read leaves swap as it is.
    disks=$(${rootDisks}) && [ -n "$disks" ] || exit 0
    for disk in $disks; do
      names=$(partx --raw --noheadings --output NAME "/dev/$disk") || exit 0
      case " "''${names//$'\n'/ }" " in *" losos-swap "*) exit 0 ;; esac
    done
    # $2 is generator.early, which goes before the units the others write.
    ln -s /dev/null "$2/dev-mapper-swap.swap"
    ln -s /dev/null "$2/systemd-cryptsetup@swap.service"
  '';
in
{
  # The swap partition losos-swap describes is encrypted with a fresh random
  # key every boot rather than exposing raw swap blocks on disk.
  #
  # It was /dev/disk/by-partlabel/losos-swap, but every LosOS disk has a
  # partition by that label, and with two in a machine udev links whichever
  # it saw last: swap could come from the disk that did not boot, and the
  # other system's swap was overwritten. root and /home come from the disk
  # the boot loader started from (gpt-auto, or bios.nix's rule), so swap
  # does too: the rule below links only the losos-swap partition that sits
  # beside the mounted root.
  #
  # The two rules after it tell udisks which disks are the system's. By itself
  # it takes one on USB or an SD card for a removable drive.
  environment.etc.crypttab.text = ''
    swap ${swapLink} /dev/urandom swap,nofail
  '';

  services.udev.extraRules = ''
    SUBSYSTEM=="block", ENV{DEVTYPE}=="partition", ENV{ID_PART_ENTRY_NAME}=="losos-swap", PROGRAM="${besideRoot} $parent", SYMLINK+="${lib.removePrefix "/dev/" swapLink}"
    SUBSYSTEM=="block", ENV{DEVTYPE}=="disk", KERNEL!="loop*|zram*|dm-*", PROGRAM="${besideRoot} %k", ENV{UDISKS_SYSTEM}="1"
    SUBSYSTEM=="block", ENV{DEVTYPE}=="partition", PROGRAM="${besideRoot} $parent", ENV{UDISKS_SYSTEM}="1"
  '';

  # udev probes /dev/mapper/swap when the mapping appears, before
  # systemd-makefs has written the swap signature, and on systemd 261 no
  # change event follows the mkswap. A CRYPT- device with no filesystem on
  # record is SYSTEMD_READY=0 by 99-systemd.rules, so dev-mapper-swap.device
  # never came up and swap timed out. Asking udev to look again once the
  # signature is there is the event that went missing. A drop-in shipped as a
  # package, because a whole unit here would shadow the one
  # systemd-cryptsetup-generator writes, and systemd.services would also set
  # PATH and hide the mkswap systemd-makefs runs.
  systemd.packages = [
    (pkgs.writeTextDir "lib/systemd/system/systemd-cryptsetup@swap.service.d/udev-change.conf" ''
      [Service]
      ExecStartPost=${config.systemd.package}/bin/udevadm trigger --settle --action=change /dev/mapper/swap
    '')
  ];

  # Naming the mapping here does two things: it activates /dev/mapper/swap, and
  # a swap line in fstab is what stops systemd-gpt-auto-generator activating
  # the raw partition underneath it.
  swapDevices = [
    {
      device = "/dev/mapper/swap";
      options = [ "nofail" ];
    }
  ];

  systemd.generators.losos-no-swap = noSwapGenerator;
}
