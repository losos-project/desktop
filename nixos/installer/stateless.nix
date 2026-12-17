# LosOS's layout on the medium (losos.storage.stateless): the manifest of
# what an install runs (modules/installer-stateless.nix), where the backend
# looks for it (src/losos-installer/src/stateless/medium.rs). Being in
# this system's /etc puts the installed systems, the disko scripts and the
# flake in the medium's store. Without it the backend installs the image.
{ lib, losos, ... }:

lib.mkIf ((losos.stateless or null) != null) {
  environment.etc."losos-installer/stateless.json".source = losos.stateless;
}
