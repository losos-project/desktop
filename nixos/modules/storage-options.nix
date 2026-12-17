# LosOS's disk layout on the desktop, under losos.storage: which drives, which
# firmware, and how /persist opens. The installer writes these for one
# machine into its install-target.nix; storage.nix turns them into
# losos-project/common's disko and impermanence settings.
{ lib, ... }:

let
  inherit (lib) mkOption mkEnableOption types;
in
{
  options.losos.storage = {
    stateless = mkEnableOption ''
      LosOS's layout: a tmpfs root, the ESP at /boot, and an encrypted
      /persist (LUKS2 ext4 on LVM over every drive) from which only the
      paths storage.nix lists come back at boot. Off, the disk is the image
      systemd-repart grows on first boot (disk.nix)'';

    drives = mkOption {
      type = types.listOf types.str;
      default = [ ];
      example = [ "/dev/disk/by-id/nvme-Samsung_SSD_980_1TB_S64ANS0T000000" ];
      description = ''
        The drives the layout covers, by a stable path. The first carries
        the ESP, the BIOS boot partition and swap; every drive gives the
        rest of its space to the volume group under /persist.
      '';
    };

    bios = mkOption {
      type = types.bool;
      default = false;
      description = ''
        Whether the machine starts by legacy BIOS, so the first drive gets
        a BIOS boot partition for GRUB's core image. x86_64 only.
      '';
    };

    tpm = mkOption {
      type = types.bool;
      default = true;
      description = ''
        Whether /persist opens from a TPM2 token the installer enrols, with
        no PCRs, so an update never locks the machine out. Off, the key
        file rides in the initrd on the ESP, which protects nothing once
        the disk is taken.
      '';
    };

    espSize = mkOption {
      type = types.str;
      default = "1G";
      description = ''
        Size of the ESP. It holds GRUB and a kernel and initrd for every
        generation in the boot menu; the desktop's initrd carries Plymouth
        and the graphics drivers, so it is larger than LosOS's 500M.
      '';
    };

    swapSize = mkOption {
      type = types.str;
      default = "8G";
      description = ''
        Size of the swap partition, `losos-swap`, keyed from /dev/urandom
        at every boot (disk.nix's crypttab line). The installer sets it to
        the machine's memory.
      '';
    };

    fillPercent = mkOption {
      type = types.ints.between 50 100;
      default = 90;
      description = ''
        How much of the volume group /persist takes at install. The rest
        stays free so the volume can grow online (lvextend, cryptsetup
        resize, resize2fs) as the Nix store under it grows.
      '';
    };
  };

}
