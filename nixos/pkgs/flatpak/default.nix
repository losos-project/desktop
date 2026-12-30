# The hardened copies of Flathub's runtimes, and the commands that make and
# publish them (docs/flatpak-remote.md).
{ pkgs }:

rec {
  flatpakHardenedMalloc = pkgs.callPackage ./hardened-malloc.nix { };
  flatpakRuntime = import ./runtime.nix { inherit pkgs; };
  losos-flatpak-mirror = import ./mirror-script.nix {
    inherit pkgs;
    runtime = flatpakRuntime;
  };
  losos-flatpak-publish = import ./publish-script.nix { inherit pkgs; };
  losos-flatpak-app-results = import ./app-results-script.nix { inherit pkgs; };
}
