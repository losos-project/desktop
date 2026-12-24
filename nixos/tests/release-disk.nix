# A release disk for the installer's VM tests, which have no network: an ISO
# 9660 image labelled LOSOS-RELEASE holding the sysupdate files a release
# publishes, with a manifest signed as push signs one, by GPG and by the
# release key. Both keys are made here and thrown away, so a test gives the
# installer `pubring` and `releaseSigned` to check it against.
{ pkgs, updateImages }:

let
  disk =
    pkgs.runCommand "losos-release-disk"
      {
        nativeBuildInputs = with pkgs.buildPackages; [
          gnupg
          openssl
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

        manifest=$(mktemp -d)
        (cd ${updateImages} && sha256sum -- *) > "$manifest/SHA256SUMS"
        gpg --batch --detach-sign --output "$manifest/SHA256SUMS.gpg" "$manifest/SHA256SUMS"

        openssl genpkey -algorithm ed25519 -out release.key
        openssl pkey -in release.key -pubout -out $releaseKey
        openssl pkeyutl -sign -inkey release.key -rawin \
          -in "$manifest/SHA256SUMS" -out "$manifest/SHA256SUMS.sig"

        xorriso -as mkisofs -iso-level 3 -rational-rock -volid LOSOS-RELEASE \
          -output $out ${updateImages} "$manifest"
      '';
in
disk
// {
  releaseSigned = pkgs.callPackage ../pkgs/losos-release-signed.nix { keys = [ disk.releaseKey ]; };
}
