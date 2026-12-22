# A release disk for the installer's VM tests, which have no network: an ISO
# 9660 image labelled LOSOS-RELEASE holding the sysupdate files a release
# publishes, with a manifest signed as push signs one. The key is made here and
# thrown away, so a test gives the installer `pubring` to check it against.
{ pkgs, updateImages }:

pkgs.runCommand "losos-release-disk"
  {
    nativeBuildInputs = with pkgs.buildPackages; [
      gnupg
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

    manifest=$(mktemp -d)
    (cd ${updateImages} && sha256sum -- *) > "$manifest/SHA256SUMS"
    gpg --batch --detach-sign --output "$manifest/SHA256SUMS.gpg" "$manifest/SHA256SUMS"

    xorriso -as mkisofs -iso-level 3 -rational-rock -volid LOSOS-RELEASE \
      -output $out ${updateImages} "$manifest"
  ''
