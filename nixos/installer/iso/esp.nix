# The installer medium's FAT partition (../iso.nix), which UEFI firmware
# starts: Limine, its menu and the UKI, signed with LosOS's Secure Boot key
# when the build has it.
{
  config,
  lib,
  pkgs,
  losos,
  salmon,
  efiConf,
}:

let
  inherit (pkgs.stdenv.hostPlatform) efiArch;
  inherit (config.system.boot.loader) ukiFile;

  sb = import ../../modules/shim.nix {
    inherit pkgs;
    inherit (losos.secureBoot) privateKey certificate;
  };
  # The same SBAT-bearing Limine the installed system starts (limine-efi.nix).
  limineEfi = import ../../modules/limine-efi.nix {
    inherit pkgs;
    inherit efiArch;
  };
  limine = if sb.signInBuild then sb.sign "limine${efiArch}.efi" limineEfi else limineEfi;
  # The UKI Limine starts, signed as the installed system's are
  # (modules/secure-boot.nix).
  uki =
    if sb.signInBuild then
      sb.sign "installer.efi" "${config.system.build.uki}/${ukiFile}"
    else
      "${config.system.build.uki}/${ukiFile}";
  starters = sb.removable limine;
in
# What starts Limine at the removable-media boot path: Limine alone, or
# shim with Limine beside it under the name shim loads, and the UKI Limine
# starts, which is nowhere else on the medium. Sized from its contents as nixpkgs sizes
# its own EFI image: a tenth more for FAT's own overhead, rounded up to a
# whole MiB.
pkgs.runCommand "losos-installer-esp.img"
  {
    nativeBuildInputs = with pkgs.buildPackages; [
      dosfstools
      mtools
    ];
  }
  ''
    size=$(du --block-size=1 --apparent-size --total \
      ${toString (lib.attrValues starters)} \
      ${efiConf} ${salmon} ${uki} \
      | tail -n 1 | cut -f1)
    size=$(( (size * 110 / 100 / 1048576 + 8) * 1048576 ))
    truncate --size=$size $out
    mkfs.vfat --invariant -i 4c4f534f -n LOSOS-EFI $out
    mmd -i $out ::/EFI ::/EFI/BOOT ::/EFI/Linux ::/limine
    ${lib.concatStrings (
      lib.mapAttrsToList (target: source: ''
        mcopy -i $out ${source} ::${target}
      '') starters
    )}
    mcopy -i $out ${efiConf} ::/limine.conf
    mcopy -i $out ${efiConf} ::/EFI/BOOT/limine.conf
    mcopy -i $out ${salmon} ::/limine/salmon.png
    mcopy -i $out ${uki} ::/EFI/Linux/installer.efi
    fsck.vfat -n $out
  ''
