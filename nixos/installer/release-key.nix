# The checks of a release that sysupdate cannot make, on the installer ISO, at
# the paths losos-installer looks for them: the release key's signature
# (modules/release-key.nix, src/losos-installer/src/signature.rs) and GitHub's
# attestation (modules/release-attestation.nix, attestation.rs there). Without
# a key, or a repository whose releases are attested, there is no program, and
# that check is left out.
{ lib, losos, ... }:

{
  environment.etc = {
    "losos/release-signed" = lib.mkIf (losos.releaseSigned != null) {
      source = lib.getExe losos.releaseSigned;
    };
    "losos/release-attested" = lib.mkIf (losos.releaseAttested != null) {
      source = lib.getExe losos.releaseAttested;
    };
  };
}
