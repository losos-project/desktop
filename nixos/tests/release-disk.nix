# A release disk for the installer's VM tests, which have no network: an ISO
# 9660 image labelled LOSOS-RELEASE holding the sysupdate files a release
# publishes, its EFI programs and its manifest signed as push signs them. The
# manifest's key is made here and thrown away, so a test gives the installer
# `pubring` to check it against.
{ pkgs, updateImages }:

let
  key = import ./secure-boot-key.nix { inherit pkgs; };
in
pkgs.runCommand "losos-release-disk"
  {
    nativeBuildInputs = with pkgs.buildPackages; [
      gnupg
      sbsigntool
      xorriso
    ];
    outputs = [
      "out"
      "pubring"
    ];
  }
  ''
    export GNUPGHOME=$(mktemp -d)
    gpg --batch --passphrase "" --quick-gen-key 'LosOS Desktop release (test)' ed25519 sign never
    gpg --batch --export > $pubring

    release=$(mktemp -d)
    for file in ${updateImages}/*; do
      case $file in
        *.efi)
          sbsign --key ${key}/key.pem --cert ${key}/cert.pem \
            --output "$release/''${file##*/}" "$file"
          ;;
        *) ln -s "$file" "$release/" ;;
      esac
    done
    (cd "$release" && sha256sum -- *) > SHA256SUMS
    gpg --batch --detach-sign --output "$release/SHA256SUMS.gpg" SHA256SUMS
    mv SHA256SUMS "$release/"

    xorriso -as mkisofs -iso-level 3 -rational-rock -follow-links -volid LOSOS-RELEASE \
      -output $out "$release"
  ''
