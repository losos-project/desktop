# How LosOS's layout (losos.storage.stateless) boots: GRUB, as LosOS boots,
# with losos-project/common's boot assessment counting the tries of each
# new generation in GRUB's environment block.
#
#   UEFI  firmware -> ESP (/boot): GRUB at the removable-media path
#         -> a generation's kernel and initrd from /boot/kernels
#   BIOS  firmware -> MBR -> GRUB's core in the BIOS boot partition
#         (losos.storage.bios) -> the same menu on the ESP
#
# The image's own chain stays as it is while the switch is off: Limine and
# UKIs (limine.nix, uki-files.nix), gpt-auto root and repart (disk.nix).
# With it on, those are what this turns off, because the layout is disko's
# and the menu is NixOS's: the root is a tmpfs from fstab, the initrd
# repartitions nothing, and nothing writes Limine or its menu to the ESP.
#
# A generation passes when the display manager is up and its login screen
# appeared (the health gate); one that does not, within its tries, gives way to the last one that did.
# GRUB here is unsigned: Secure Boot on this chain is a later change.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.losos.storage;
  inherit (config.losos.common.branding) art palette;
  theme = import ../branding/grub.nix {
    inherit pkgs art palette;
    name = config.system.nixos.distroName;
    inherit (config.losos) version;
  };
in
{
  config = lib.mkIf cfg.stateless {
    boot.loader.grub = {
      enable = true;
      efiSupport = true;
      # Firmware finds GRUB with no boot entry, as it finds Limine on the
      # image, so installing writes no EFI variable.
      efiInstallAsRemovable = true;
      # UEFI only, unless disko names the first drive for a BIOS boot
      # partition (losos.storage.bios).
      devices = lib.mkOptionDefault [ "nodev" ];
      inherit theme;
      splashImage = "${theme}/background.png";
      backgroundColor = palette.ground;
    };

    boot.initrd.systemd.root = "fstab";
    boot.initrd.systemd.repart.enable = lib.mkForce false;
    # disk.nix's settings would otherwise make a unit of their own.
    boot.initrd.systemd.services.systemd-repart.enable = false;

    losos.common.bootAssessment = {
      enable = true;
      # derisk-display-manager.service, by its alias (display-manager.nix).
      healthGate.units = [
        "display-manager.service"
        "losos-login-health.service"
      ];
    };

    # Limine's units (limine.nix) would count UKIs GRUB never starts, write
    # a Limine menu onto GRUB's ESP and put Limine first in the firmware's
    # boot order.
    systemd.services =
      lib.genAttrs
        [
          "losos-limine-trial"
          "losos-limine-menu"
          "losos-limine-bless"
          "losos-limine-update"
          "losos-boot-order"
        ]
        (_: {
          enable = false;
        });
  };
}
