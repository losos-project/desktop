# The release key's check on the installer ISO (modules/release-key.nix), at
# the path losos-installer looks for it (src/losos-installer/src/signature.rs).
# Without a key there is no program, and the GPG signature is checked alone.
{ lib, losos, ... }:

{
  environment.etc = lib.mkIf (losos.releaseSigned != null) {
    "losos/release-signed".source = lib.getExe losos.releaseSigned;
  };
}
