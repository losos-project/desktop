# Limine's EFI program for this architecture, with an .sbat section.
#
# Limine 12 ships no .sbat section. Shim 15.3 and later refuses a second
# stage without one, so the section is added here, after the image's own
# sections (limine-sbat.py). The signature, when there is a key, is over
# this file. limine.losos is LosOS's own generation, the way a
# distributor's line is, so a later revocation can name this build without
# naming every Limine. Generation 1 had no limine-secure-boot.patch.
# limine-retire-old.patch has this build revoke it: with Secure Boot on, it
# writes the oldest generation that may still start into shim's list in the
# firmware. Raise both numbers together, and the one in the patch only once
# no release a machine may fall back to has the older Limine.
#
# Limine ignores Secure Boot unless the hash of limine.conf is written into
# its program, and that menu is rewritten at every boot, on a machine without
# the key that signs the program (docs/secure-boot.md). limine-secure-boot.patch
# has it keep to Secure Boot anyway: no editor, and no protocol but `efi`,
# which the firmware and shim check. It also leaves out the TPM measurements
# Limine adds under Secure Boot: nothing here reads them, and with them on, a
# UKI that fails to load stops the start instead of returning to the menu.
# With Secure Boot off, and on a BIOS (stock pkgs.limine), nothing differs.
#
# Called by limine.nix for the installed system and by the installer's
# iso.nix for the medium. Both sign it with the same key.
{
  pkgs,
  efiArch,
}:

let
  limine = pkgs.limine.overrideAttrs (old: {
    patches = (old.patches or [ ]) ++ [
      ../patches/limine-secure-boot.patch
      ../patches/limine-retire-old.patch
    ];
  });
  limineEfi = "${limine}/share/limine/BOOT${pkgs.lib.toUpper efiArch}.EFI";
  sbatCsv = pkgs.writeText "limine.sbat.csv" ''
    sbat,1,SBAT Version,sbat,1,https://github.com/rhboot/shim/blob/main/SBAT.md
    limine,1,Limine,limine,${pkgs.limine.version},https://github.com/limine-bootloader/limine
    limine.losos,2,LosOS Desktop,limine,${pkgs.limine.version},https://github.com/losos-project/desktop
  '';
in
pkgs.runCommand "limine-sbat-${efiArch}.efi"
  {
    nativeBuildInputs = [
      pkgs.buildPackages.binutils
      pkgs.buildPackages.python3
    ];
  }
  ''
    objcopy \
      --add-section .sbat=${sbatCsv} \
      --set-section-flags .sbat=contents,alloc,load,readonly,data \
      ${limineEfi} $out
    python3 ${./limine-sbat.py} $out
    grep -aq 'sbat,1,SBAT Version' $out
    grep -aq 'limine.losos,' $out
  ''
