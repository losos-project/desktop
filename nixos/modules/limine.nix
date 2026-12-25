# Limine, the boot loader on every PC (docs/boot-loaders.md):
#
#   UEFI  firmware -> ESP: Limine -> chainloads the newest UKI -> systemd-stub
#   BIOS  firmware -> MBR -> Limine's stage in the BIOS boot partition
#         (bios.nix) -> the newest UKI's kernel, initrd and command line
#
# The menu is limine.conf on the ESP, rewritten from the UKI file names by
# losos-limine-menu. The salmon and the palette are the same pictures
# branding builds for the rest of boot. losos-limine-bless settles a UKI's
# tries in its file name once a boot succeeds. losos-limine-trial spends one
# try as soon as userspace can see the ESP, because Limine cannot rename a
# file.
#
# The file Limine is started from is still named grub*.efi. Fedora's
# Microsoft-signed shim loads \grub<arch>.efi from beside itself
# (shim.nix, secondStage). The bytes are Limine.
#
# With LosOS's Secure Boot key (secure-boot.nix), Microsoft-signed shim is
# what firmware starts, and it starts this Limine signed (shim.nix):
#
#   UEFI  firmware -> ESP: shim -> Limine -> chainloads the UKI, through
#         shim's LoadImage, which checks it against the MOK list
#
# NixOS's own GRUB module stays off (boot.nix): it would install GRUB into a
# running system and regenerate a menu on every rebuild, and this OS is an
# image that is never rebuilt in place. The image and the installer put
# Limine on the ESP, and losos-limine-update (limine-update.nix) replaces it
# with the one in /usr once an update has booted well, as systemd-boot-update does for
# systemd-boot. A disk that still starts the previous loader (GRUB, or
# systemd-boot) is moved over to Limine by that same unit.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.losos;
  inherit (cfg) arch;
  inherit (config.image.repart.verityStore) partitionIds;
  sb = config.system.build.secureBoot;
  withSbat = import ./limine-efi.nix {
    inherit pkgs;
    efiArch = arch.efi;
  };

  # The salmon Limine centres on the dark ground (losos-project/common).
  wallpaper = config.losos.common.branding.art.framed "640x420";

  limineMenu = import ./limine-menu.nix {
    inherit
      config
      lib
      pkgs
      wallpaper
      ;
  };

  # Limine's EFI program, with the SBAT section above, signed with
  # LosOS's key when there is one so shim will start it. A release's build has
  # no key: its signed copy is a file of its own (limine-release.nix).
  efi = pkgs.runCommand "losos-limine-${arch.efi}" { } ''
    mkdir $out
    cp ${if sb.signInBuild then sb.sign "limine${arch.efi}.efi" withSbat else withSbat} $out/limine.efi
  '';

  # A menu the image can boot before losos-limine-menu has rewritten it
  # from the UKIs. The writer replaces it once those are on the disk.
  # No serial: on UEFI that flag skips the graphical terminal. BIOS reads
  # /limine.conf, which the writer gives a serial console.
  stubConf = pkgs.writeText "limine.conf" ''
    timeout: 3
    wallpaper: boot():/limine/salmon.png
    wallpaper_style: centered
    backdrop: 0a0e12
    term_background: 800a0e12
    term_foreground: e2e8ee
    term_background_bright: 48b3c0
    term_foreground_bright: 0a0e12
    interface_branding: ${config.system.nixos.distroName}
    interface_branding_colour: 48b3c0
    interface_help_colour: 94a2b0
  '';

  # Everything on the ESP that starts Limine: shim and MokManager beside
  # it with Secure Boot's key, at the removable-media path and at a path
  # of its own; and the certificate MokManager enrolls (shim.nix).
  starters =
    sb.removable "${efi}/limine.efi"
    // {
      "/EFI/losos/${sb.secondStage}" = "${efi}/limine.efi";
      "/limine/salmon.png" = "${wallpaper}";
      "/limine.conf" = stubConf;
      "/EFI/BOOT/limine.conf" = stubConf;
      "/EFI/losos/limine.conf" = stubConf;
      "/limine-bios.sys" = "${pkgs.limine}/share/limine/limine-bios.sys";
    }
    // lib.optionalAttrs sb.enable {
      "/EFI/losos/shim${arch.efi}.efi" = sb.shimFile;
      "/EFI/losos/mm${arch.efi}.efi" = sb.mokManagerFile;
    };

  # Replaces the Limine on the ESP with this version's.
  update = import ./limine-update.nix {
    inherit
      config
      lib
      pkgs
      efi
      limineMenu
      ;
  };

  bootOrder = import ./limine-boot-order.nix { inherit pkgs; };
in
{
  imports = [
    ./limine-tries.nix
    ./limine-units.nix
  ];

  system.build.limine = {
    inherit
      wallpaper
      efi
      starters
      update
      bootOrder
      limineMenu
      ;
    inherit (pkgs) efibootmgr;
  };

  # image.nix and the installer run this on the disk after its UKIs are
  # copied. It writes limine.conf and installs Limine's BIOS
  # boot code. The ESP need not be mounted: the program reads the disk.
  system.build.limineInstall = limineMenu;

  environment.systemPackages = [ limineMenu ];

  # The removable-media path, which firmware boots with no boot entry
  # registered, so this image needs no efibootmgr and no install step; and
  # a copy at the path of its own that the Windows installer registers with
  # the firmware, where Windows' fallback owns the first one.
  image.repart.partitions.${partitionIds.esp}.contents = lib.mapAttrs (_: source: {
    inherit source;
  }) starters;
}
