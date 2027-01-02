# A machine template's disk (../common.nix): the image that ships, and how a
# machine made from it grows onto its own.
{
  config,
  lib,
  pkgs,
  modulesPath,
  ...
}:

let
  efiArch = pkgs.stdenv.hostPlatform.efiArch;
  inherit (config.losos.guest) name;
in
{
  imports = [
    "${modulesPath}/image/repart.nix"
    ../../modules/glibc-fixes.nix
  ];

  losos.glibcFixes.partition = "root";

  # The firmware boots the UKI straight from the ESP's fallback path. No boot
  # loader, because a machine never chooses between generations: a new
  # template makes new machines.
  boot.loader.grub.enable = false;
  fileSystems."/" = {
    device = "/dev/disk/by-partlabel/${name}";
    fsType = "ext4";
    # ext4 grows while mounted, once repart has made the partition larger.
    autoResize = true;
  };

  # A machine's disk is larger than the template that is its base, and the
  # root partition takes the rest of it the first time the machine boots.
  # The disk is always vda: losos-machine gives a machine one virtio
  # disk and nothing else. Partitions repart has no definition for, the
  # ESP, are left as they are.
  boot.initrd.systemd.repart = {
    enable = true;
    device = "/dev/vda";
  };
  systemd.repart.partitions.root.Type = "root";

  image.repart = {
    enable = true;
    inherit name;
    partitions = {
      esp = {
        contents."/EFI/BOOT/BOOT${lib.toUpper efiArch}.EFI".source =
          "${config.system.build.uki}/${config.system.boot.loader.ukiFile}";
        repartConfig = {
          Type = "esp";
          Format = "vfat";
          SizeMinBytes = "128M";
        };
      };
      root = {
        storePaths = [ config.system.build.toplevel ];
        repartConfig = {
          Type = "root";
          Format = "ext4";
          Label = name;
          # As small as the store allows: a machine's disk is as large as
          # its owner asks (`losos-machine create --disk`, 32 GiB unless told
          # otherwise), and the first boot grows the root into it, below.
          Minimize = "guess";
        };
      };
    };
  };
}
