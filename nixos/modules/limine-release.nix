# Limine as a file of the release, beside the UKI (docs/secure-boot.md).
#
# It is the program limine.nix puts in /usr. CI signs a release once it is
# built, and /usr is sealed by then, so the Limine in /usr has no signature
# and shim refuses it with Secure Boot on. This file is outside /usr, so CI
# signs it like the UKI. sysupdate puts it in $BOOT/EFI/losos, and
# losos-limine-update (limine-update.nix) and the installer
# (limine-menu-write.sh) start from it. Not in EFI/Linux, where its name
# would read as a UKI's.
{
  config,
  lib,
  ...
}:

let
  cfg = config.losos;
  inherit (config.system.build) limine secureBoot;
  pattern = "${config.system.image.id}_@v_limine.efi";
  name = lib.replaceStrings [ "@v" ] [ cfg.version ] pattern;
in
{
  system.build.limineRelease = {
    inherit name;

    # The command that puts it in the directory `to` with `copy`, for the disk
    # (image.nix) and the release (release-artifacts.nix), or nothing without
    # Secure Boot's certificate.
    copy =
      copy: to: lib.optionalString secureBoot.enable "${copy} ${limine.efi}/limine.efi ${to}${name}";
  };

  # One of a version's set with the UKI and /usr (update.nix), so it is there
  # before that version first starts.
  systemd.sysupdate.transfers."35-limine" = lib.mkIf secureBoot.enable {
    Transfer.ProtectVersion = "%A";
    Source = {
      Type = "url-file";
      Path = cfg.update.baseUrl;
      MatchPattern = pattern;
    };
    Target = {
      Type = "regular-file";
      Path = "/EFI/losos";
      PathRelativeTo = "boot";
      MatchPattern = pattern;
      Mode = "0444";
      InstancesMax = 2;
    };
  };
}
