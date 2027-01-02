# A release disk for the installer's VM tests, which have no network: an ISO
# 9660 image labelled LOSOS-RELEASE holding the sysupdate files a release
# publishes, its EFI programs and its manifest signed as push signs them, the
# manifest by GPG and by the release key, and attested as GitHub does it. The
# keys are all made for the tests, so a test gives the installer `pubring`,
# `releaseSigned` and `releaseAttested` to check it against.
{
  pkgs,
  updateImages,
  losos-attestation-check,
}:

let
  key = import ./secure-boot-key.nix { inherit pkgs; };
  attestation = import ./attestation-keys.nix { inherit pkgs losos-attestation-check; };
  disk =
    pkgs.runCommand "losos-release-disk"
      {
        nativeBuildInputs = with pkgs.buildPackages; [
          gnupg
          openssl
          sbsigntool
          xorriso
        ];
        outputs = [
          "out"
          "pubring"
          "releaseKey"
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

        openssl genpkey -algorithm ed25519 -out release.key
        openssl pkey -in release.key -pubout -out $releaseKey
        openssl pkeyutl -sign -inkey release.key -rawin \
          -in SHA256SUMS -out "$release/SHA256SUMS.sig"
        ${attestation.attest} SHA256SUMS > "$release/attestation.json"
        mv SHA256SUMS "$release/"

        xorriso -as mkisofs -iso-level 3 -rational-rock -follow-links -volid LOSOS-RELEASE \
          -output $out "$release"
      '';
in
disk
// {
  releaseSigned = pkgs.callPackage ../pkgs/losos-release-signed.nix { keys = [ disk.releaseKey ]; };
  # The machine has no network, so only the disk's own copy is there.
  releaseAttested = attestation.attested [ ];
}
