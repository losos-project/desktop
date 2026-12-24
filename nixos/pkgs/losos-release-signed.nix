# Whether a release's manifest is signed with the release key:
#
#   losos-release-signed SHA256SUMS SHA256SUMS.sig
#
# `keys` are Ed25519 public keys in PEM, and a signature by any one of them
# will do. docs/provisioning/release-key/ says how they are made and signed
# with; release-key.nix gives the ones in nixos/keys/.
{
  lib,
  writeShellApplication,
  openssl,
  keys,
}:

writeShellApplication {
  name = "losos-release-signed";
  runtimeInputs = [ openssl ];
  text = ''
    keys=(${lib.concatMapStringsSep " " (key: lib.escapeShellArg "${key}") keys})
    for key in "''${keys[@]}"; do
      if openssl pkeyutl -verify -pubin -inkey "$key" -rawin -in "$1" -sigfile "$2" > /dev/null; then
        exit 0
      fi
    done
    echo "The release is not signed with the LosOS Desktop release key." >&2
    exit 1
  '';
}
