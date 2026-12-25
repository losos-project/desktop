# The installer medium: an ISO 9660 filesystem holding the live system's Nix
# store as one squashfs and its UKI, and an appended FAT partition holding
# Limine as the removable-media boot path.
#
# Written to a stick, the ISO reads as a GPT disk with that FAT partition as
# its ESP; burnt to a disc, El Torito points the firmware at the same
# partition. UEFI firmware starts Limine, which shows the installed system's
# salmon and chainloads the UKI from the FAT. nixpkgs' iso-image.nix is not
# used because it is built around a GRUB menu generated per kernel and
# syslinux, and around a Nix that registers the store at boot, none of
# which is here.
#
# A legacy BIOS PC starts it too, with Limine's CD boot image,
# because the OS it installs starts on one (modules/bios.nix). That Limine
# reads limine.conf from the ISO and starts the UKI's kernel and initrd.
#
# With LosOS's Secure Boot key, the FAT partition starts Microsoft-signed
# shim instead, which starts Limine signed with that key (the file is still
# named grub*.efi, which is the name shim looks for), and the UKI is signed
# too (modules/shim.nix).
{
  config,
  lib,
  pkgs,
  modulesPath,
  losos,
  ...
}:

let
  inherit (config.system.image) version;

  # The label the initrd finds the medium by. ISO 9660 allows 32 characters.
  volumeID = "losos-${version}-${pkgs.stdenv.hostPlatform.parsed.cpu.name}";

  squashfs = pkgs.callPackage "${modulesPath}/../lib/make-squashfs.nix" {
    fileName = "nix-store";
    storeContents = [ config.system.build.toplevel ];
    # zstd decompresses several times faster than xz for a few percent more
    # size, and everything the installer runs is read from here.
    comp = "zstd -Xcompression-level 19";
  };

  # The salmon Limine centres on the dark ground (losos-project/common).
  salmon = config.losos.common.branding.art.framed "640x420";
  # Limine's menus for the medium, one per firmware.
  conf = import ./iso/limine-conf.nix {
    inherit
      config
      lib
      pkgs
      salmon
      ;
  };
  # The FAT partition UEFI firmware starts Limine from.
  esp = import ./iso/esp.nix {
    inherit
      config
      lib
      pkgs
      losos
      salmon
      ;
    efiConf = conf "efi";
  };

  # Limine's BIOS CD image. xorriso points El Torito at it, and
  # `limine bios-install` finishes the ISO afterwards. The conf and
  # limine-bios.sys are grafted onto the ISO, which is where that stage
  # looks for them.
  bios = {
    cd = "${pkgs.limine}/share/limine/limine-bios-cd.bin";
    sys = "${pkgs.limine}/share/limine/limine-bios.sys";
  };
in
{
  assertions = [
    {
      assertion = lib.stringLength volumeID <= 32;
      message = "The installer's volume ID ${volumeID} is longer than ISO 9660's 32 characters.";
    }
  ];

  # The root is a tmpfs; the store is the squashfs with a tmpfs over it, as on
  # nixpkgs' own ISOs. The writable layer is what lets a unit's generated files
  # and the like land in /nix/store at runtime without touching the medium.
  fileSystems = {
    "/" = {
      fsType = "tmpfs";
      options = [ "mode=0755" ];
    };
    "/iso" = {
      device = "/dev/disk/by-label/${volumeID}";
      fsType = "iso9660";
      neededForBoot = true;
      noCheck = true;
    };
    "/nix/.ro-store" = {
      fsType = "squashfs";
      device = "/sysroot/iso/nix-store.squashfs";
      options = [
        "loop"
        "threads=multi"
      ];
      neededForBoot = true;
    };
    "/nix/.rw-store" = {
      fsType = "tmpfs";
      options = [ "mode=0755" ];
      neededForBoot = true;
    };
    "/nix/store" = {
      overlay = {
        lowerdir = [ "/nix/.ro-store" ];
        upperdir = "/nix/.rw-store/store";
        workdir = "/nix/.rw-store/work";
      };
      neededForBoot = true;
    };
  };

  boot.initrd.availableKernelModules = [
    "squashfs"
    "iso9660"
    "sr_mod"
    "usb_storage"
    "uas"
    "overlay"
  ];
  boot.initrd.kernelModules = [
    "loop"
    "overlay"
  ];

  system.build.isoImage =
    pkgs.runCommand "losos-installer_${version}_${pkgs.stdenv.hostPlatform.parsed.cpu.name}.iso"
      {
        nativeBuildInputs = [
          pkgs.buildPackages.xorriso
          pkgs.buildPackages.limine
        ];
      }
      ''
        xorriso -as mkisofs \
          -iso-level 3 \
          -full-iso9660-filenames \
          -joliet -joliet-long \
          -rational-rock \
          -volid ${volumeID} \
          -appid "LosOS Desktop installer" \
          -partition_offset 16 \
          -append_partition 2 C12A7328-F81F-11D2-BA4B-00A0C93EC93B ${esp} \
          -appended_part_as_gpt \
          -b boot/limine-bios-cd.bin \
          -no-emul-boot -boot-load-size 4 -boot-info-table \
          -eltorito-alt-boot \
          -e --interval:appended_partition_2:all:: \
          -no-emul-boot \
          -graft-points \
          -output $out \
          nix-store.squashfs=${squashfs} \
          boot/limine-bios-cd.bin=${bios.cd} \
            boot/limine-bios.sys=${bios.sys} \
            boot/limine.conf=${conf "bios"} \
            boot/salmon.png=${salmon} \
            boot/linux=${config.boot.uki.settings.UKI.Linux} \
            boot/initrd=${config.boot.uki.settings.UKI.Initrd}
          limine bios-install $out
      '';
}
