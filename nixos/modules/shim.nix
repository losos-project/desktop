# What Secure Boot needs on an ESP (docs/secure-boot.md): Fedora's
# Microsoft-signed shim at the path firmware starts, Limine beside it,
# MokManager, and LosOS's certificate for MokManager to enroll. Plain data,
# called by secure-boot.nix for the image and by the installer's iso.nix for
# its medium.
#
#   firmware (Microsoft's keys) -> shim -> Limine (LosOS's key, in MokList)
#     -> the UKI (LosOS's key), which Limine loads through shim's LoadImage
#
# Release artifacts leave `nix build` UNSIGNED on purpose: Nix builds stay
# pure and sandboxed, and CI signs the UKIs, the release's own copy of Limine
# (limine-release.nix), the installer ISO, and the disk image after the build with
# `losos-desktop-sign` inside the `secure-boot` GitHub Environment. Only VM
# tests pass an in-store throwaway `privateKey` to sign inside the build
# sandbox.
#
# The second stage's file name is grub<arch>.efi (Fedora shim's DEFAULT_LOADER).
# The file is Limine, patched with an SBAT section (limine-efi.nix).
{
  pkgs,
  # Throwaway in-store key path for VM tests only, or null for post-build signing.
  privateKey,
  # Public signing certificate, in PEM, or null when Secure Boot is off.
  certificate,
}:

let
  inherit (pkgs) lib;
  efi = pkgs.stdenv.hostPlatform.efiArch;
  EFI = lib.toUpper efi;
  shim = pkgs.shim-signed;
in
rec {
  # Whenever a certificate is committed, lay out shim, MokManager, and the
  # enrollment cert on the ESP so post-build signing (losos-desktop-sign) can
  # sign Limine and the UKIs in place. With Secure Boot off, shim starts the
  # unsigned binaries directly.
  enable = certificate != null;

  # In-build signing is reserved for throwaway VM test keys in the Nix store.
  signInBuild =
    privateKey != null
    && (
      certificate != null
      || throw "losos.secureBoot.privateKey is set, but there is no certificate to go with it (nixos/keys/secure-boot.crt, docs/secure-boot.md)."
    )
    && (
      lib.hasPrefix builtins.storeDir privateKey
      || throw "losos.secureBoot.privateKey must not point outside the Nix store; sign release artifacts post-build with losos-desktop-sign (docs/secure-boot.md)."
    );

  # Signs an EFI binary inside the sandbox using a throwaway in-store test key.
  sign =
    name: file:
    pkgs.runCommand name
      {
        nativeBuildInputs = [ pkgs.buildPackages.openssl ];
      }
      ''
        key=${privateKey}
        if [ "$(openssl pkey -in "$key" -pubout)" != "$(openssl x509 -in ${certificate} -noout -pubkey)" ]; then
          echo "The Secure Boot test key $key is not the key of ${certificate}." >&2
          exit 1
        fi
        ${pkgs.buildPackages.systemdUkify}/lib/systemd/systemd-sbsign sign \
          --private-key="$key" --certificate=${certificate} --output=$out ${file}
      '';

  # MokManager's "Enroll key from disk" reads DER, and lists the ESP's top
  # directory first, so the file says what it is for where a person looks.
  certificateDer = pkgs.runCommand "losos-secure-boot.cer" {
    nativeBuildInputs = [ pkgs.buildPackages.openssl ];
  } "openssl x509 -in ${certificate} -outform der -out $out";
  enrolPath = "/ENROLL_THIS_KEY_IN_MOKMANAGER.cer";

  shimFile = "${shim}/shim${efi}.efi";
  mokManagerFile = "${shim}/mm${efi}.efi";

  # Fedora's shim loads this name from beside itself. The file is Limine.
  secondStage = "grub${efi}.efi";

  starting =
    dir: name: loader:
    if enable then
      {
        "${dir}/${name}" = shimFile;
        "${dir}/${secondStage}" = loader;
        "${dir}/mm${efi}.efi" = mokManagerFile;
      }
    else
      { "${dir}/${name}" = loader; };

  removable =
    loader:
    starting "/EFI/BOOT" "BOOT${EFI}.EFI" loader
    // lib.optionalAttrs enable { ${enrolPath} = certificateDer; };
}
